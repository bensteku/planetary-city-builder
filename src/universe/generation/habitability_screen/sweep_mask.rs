use super::super::super::model::{
    BodyId, BodyRecord, CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION, HabitabilityScreenSettings,
    OrbitalFamilyId, OrbitalFrameId, OrbitalFrameRecord,
};
use super::super::super::orbit::OrbitalPosition;
use super::super::planet_zones::PlanetOrbitParent;
use super::phase::PhaseSnapshot;
use super::{HabitabilityScreenGenerationError, grid};

/// Builds a conservative row-major mask for one barycentric family grid.
#[derive(Clone, Copy)]
pub(super) struct SweepMaskContext<'a> {
    pub(super) circumstellar_families: &'a [PlanetOrbitParent],
    pub(super) stars: &'a [BodyRecord],
    pub(super) frames: &'a [OrbitalFrameRecord],
    pub(super) phase_samples: &'a [PhaseSnapshot],
    pub(super) phase_samples_per_orbit: u16,
    pub(super) settings: HabitabilityScreenSettings,
    pub(super) maximum_planet_eccentricity: f64,
    pub(super) grid_half_extent_m: f64,
}

pub(super) fn barycentric_sweep_mask(
    barycentric_family: &PlanetOrbitParent,
    context: &SweepMaskContext<'_>,
) -> Result<Vec<bool>, HabitabilityScreenGenerationError> {
    let SweepMaskContext {
        circumstellar_families,
        stars,
        frames,
        phase_samples,
        phase_samples_per_orbit,
        settings,
        maximum_planet_eccentricity,
        grid_half_extent_m,
    } = *context;
    let family_id = barycentric_family.family_id;
    let OrbitalFamilyId::Circumbarycentric { frame } = family_id else {
        return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
            family_id,
        ));
    };
    if circumstellar_families.is_empty() {
        return Ok(vec![false; usize::from(settings.cells_per_side).pow(2)]);
    }
    let Some(barycenter_index) = frames.iter().position(|candidate| candidate.id == frame) else {
        return Err(HabitabilityScreenGenerationError::MissingFamilyCenter(
            family_id,
        ));
    };
    let side = usize::from(settings.cells_per_side);
    let cell_width_m = 2.0 * grid_half_extent_m / side as f64;
    let cell_half_diagonal_m = cell_width_m / std::f64::consts::SQRT_2;
    let mut suppressed = vec![false; side * side];
    let barycenter_plane = grid::plane_projection(barycentric_family.plane_reference);

    for circumstellar_family in circumstellar_families {
        let OrbitalFamilyId::Circumstellar { host } = circumstellar_family.family_id else {
            continue;
        };
        let Some(host_index) = stars.iter().position(|star| star.id == host) else {
            return Err(HabitabilityScreenGenerationError::MissingFamilyCenter(
                circumstellar_family.family_id,
            ));
        };
        let phase_coverage_padding_m =
            phase_coverage_padding_m(frame, host, stars, frames, phase_samples_per_orbit)?;
        let maximum_orbit_extent_m =
            circumstellar_family.radius_range_m.max * (1.0 + maximum_planet_eccentricity);
        if !maximum_orbit_extent_m.is_finite() || maximum_orbit_extent_m <= 0.0 {
            return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
                circumstellar_family.family_id,
            ));
        }
        // The fractional margin expands the physical apoapsis support in metres.
        let physical_margin_m = maximum_orbit_extent_m * CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION;
        let cell_padding_m = cell_half_diagonal_m;
        let total_padding_m = physical_margin_m + phase_coverage_padding_m + cell_padding_m;
        let search_radius_m = maximum_orbit_extent_m + total_padding_m;
        if !search_radius_m.is_finite() {
            return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
                circumstellar_family.family_id,
            ));
        }
        let host_plane = grid::plane_projection(circumstellar_family.plane_reference);

        for sample in phase_samples {
            let Some(barycenter_position_m) = sample.frames.get(barycenter_index).copied() else {
                return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
            };
            let Some(host_position_m) = sample.stars.get(host_index).copied() else {
                return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
            };
            let host_from_barycenter_m = subtract(host_position_m, barycenter_position_m);
            let (center_x_m, center_y_m, _) = barycenter_plane.coordinates(host_from_barycenter_m);
            let Some(x_range) = cell_range(
                center_x_m,
                search_radius_m,
                grid_half_extent_m,
                cell_width_m,
                side,
            ) else {
                continue;
            };
            let Some(y_range) = cell_range(
                center_y_m,
                search_radius_m,
                grid_half_extent_m,
                cell_width_m,
                side,
            ) else {
                continue;
            };

            for iy in y_range {
                let y_m = -grid_half_extent_m + (iy as f64 + 0.5) * cell_width_m;
                for ix in x_range.clone() {
                    let index = iy * side + ix;
                    if suppressed[index] {
                        continue;
                    }
                    let x_m = -grid_half_extent_m + (ix as f64 + 0.5) * cell_width_m;
                    let cell_from_barycenter_m = barycenter_plane.system_offset(x_m, y_m);
                    let cell_from_host_m = subtract(cell_from_barycenter_m, host_from_barycenter_m);
                    let (local_x_m, local_y_m, local_height_m) =
                        host_plane.coordinates(cell_from_host_m);
                    let radial_distance_m = local_x_m.hypot(local_y_m);
                    let distance_outside_orbit_support_m =
                        (radial_distance_m - maximum_orbit_extent_m).max(0.0);
                    let distance_to_support_m =
                        distance_outside_orbit_support_m.hypot(local_height_m);
                    suppressed[index] = distance_to_support_m <= total_padding_m;
                }
            }
        }
    }

    Ok(suppressed)
}

/// Bounds phase-lattice displacement for a host relative to one barycenter.
/// Shared ancestor motion cancels; distinct child branches retain their full relative orbit.
fn phase_coverage_padding_m(
    family_frame: OrbitalFrameId,
    host: BodyId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    samples_per_orbit: u16,
) -> Result<f64, HabitabilityScreenGenerationError> {
    let sample_count = f64::from(samples_per_orbit);
    if !sample_count.is_finite() || sample_count <= 0.0 {
        return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
    }
    let half_phase_step_rad = std::f64::consts::PI / sample_count;
    let mut padding_m = 0.0;
    for frame in frames {
        let host_branch = branch_below_frame_for_star(frame.id, host, stars, frames);
        let family_branch = branch_below_frame(frame.id, family_frame, frames);
        if host_branch == family_branch || (host_branch.is_none() && family_branch.is_none()) {
            continue;
        }
        let Some(orbit) = frame.relative_orbit else {
            return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
        };
        let phase_derivative_bound_m = orbit.semi_major_axis_m
            * ((1.0 + orbit.eccentricity) / (1.0 - orbit.eccentricity)).sqrt();
        padding_m += phase_derivative_bound_m * half_phase_step_rad;
    }
    if padding_m.is_finite() {
        Ok(padding_m)
    } else {
        Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum OrbitalBranch {
    Body(BodyId),
    Frame(OrbitalFrameId),
}

fn branch_below_frame_for_star(
    ancestor: OrbitalFrameId,
    host: BodyId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Option<OrbitalBranch> {
    let star = stars.iter().find(|star| star.id == host)?;
    let mut branch = OrbitalBranch::Body(star.id);
    let mut parent_id = star.parent_frame?;
    loop {
        if parent_id == ancestor {
            return Some(branch);
        }
        let parent = frames.iter().find(|frame| frame.id == parent_id)?;
        branch = OrbitalBranch::Frame(parent_id);
        parent_id = parent.parent_frame?;
    }
}

fn branch_below_frame(
    ancestor: OrbitalFrameId,
    frame_id: OrbitalFrameId,
    frames: &[OrbitalFrameRecord],
) -> Option<OrbitalBranch> {
    let mut child_id = frame_id;
    loop {
        let child = frames.iter().find(|frame| frame.id == child_id)?;
        let parent_id = child.parent_frame?;
        if parent_id == ancestor {
            return Some(OrbitalBranch::Frame(child_id));
        }
        child_id = parent_id;
    }
}

fn cell_range(
    center_m: f64,
    radius_m: f64,
    grid_half_extent_m: f64,
    cell_width_m: f64,
    side: usize,
) -> Option<std::ops::Range<usize>> {
    let minimum_m = center_m - radius_m;
    let maximum_m = center_m + radius_m;
    if !minimum_m.is_finite()
        || !maximum_m.is_finite()
        || maximum_m < -grid_half_extent_m
        || minimum_m >= grid_half_extent_m
    {
        return None;
    }
    let start = (((minimum_m + grid_half_extent_m) / cell_width_m).floor()).clamp(0.0, side as f64)
        as usize;
    let end =
        (((maximum_m + grid_half_extent_m) / cell_width_m).ceil()).clamp(0.0, side as f64) as usize;
    (start < end).then_some(start..end)
}

fn subtract(first: OrbitalPosition, second: OrbitalPosition) -> OrbitalPosition {
    OrbitalPosition {
        x_m: first.x_m - second.x_m,
        y_m: first.y_m - second.y_m,
        z_m: first.z_m - second.z_m,
    }
}
