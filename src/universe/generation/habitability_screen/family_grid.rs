use super::super::super::model::{
    BodyRecord, CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT, HabitabilityCell,
    HabitabilityScreenSettings, OrbitalFamilyId, OrbitalFamilyKind, OrbitalFamilyScreen,
    OrbitalFrameRecord,
};
use super::super::planet_zones::PlanetOrbitParent;
use super::flux::{self, StellarSource};
use super::phase::PhaseSnapshot;
use super::{FamilyCenter, HabitabilityScreenGenerationError, grid, sweep_mask};

const RADIAL_EXTENT_SAMPLES: usize = 64;
// Dimensionless padding maps sampled physical metres to a slightly larger physical-metre extent.
const GRID_EXTENT_SAFETY_MARGIN: f64 = 1.05;

#[derive(Clone, Copy)]
pub(super) struct FamilyGridContext<'a> {
    pub(super) stars: &'a [BodyRecord],
    pub(super) frames: &'a [OrbitalFrameRecord],
    pub(super) stellar_sources: &'a [StellarSource],
    pub(super) phase_samples: &'a [PhaseSnapshot],
    pub(super) circumstellar_families: &'a [PlanetOrbitParent],
    pub(super) sweep_phase_samples: &'a [PhaseSnapshot],
    pub(super) settings: HabitabilityScreenSettings,
    pub(super) maximum_planet_eccentricity: f64,
}

pub(super) fn build_family_grid(
    family: &PlanetOrbitParent,
    context: &FamilyGridContext<'_>,
) -> Result<OrbitalFamilyScreen, HabitabilityScreenGenerationError> {
    let FamilyGridContext {
        stars,
        frames,
        stellar_sources,
        phase_samples,
        circumstellar_families,
        sweep_phase_samples,
        settings,
        maximum_planet_eccentricity,
    } = *context;
    let range = family.radius_range_m;
    // This dimensionless excursion factor maps allowed physical semimajor-axis metres to
    // physical apoapsis metres, covering the largest generated eccentric-orbit excursion.
    let orbital_extent_m = family.radius_range_m.max * (1.0 + maximum_planet_eccentricity);
    if !valid_extent(orbital_extent_m)
        || !range.min.is_finite()
        || range.min <= 0.0
        || range.max < range.min
        || family
            .plane_reference
            .is_some_and(|reference| !reference.is_valid())
    {
        return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
            family.family_id,
        ));
    }
    let center = family_center(family.family_id, stars, frames)?;
    let plane = grid::plane_projection(family.plane_reference);
    let grid_half_extent_m = flux_visible_extent_m(
        center,
        plane,
        stellar_sources,
        phase_samples,
        settings,
        orbital_extent_m,
    )?;
    if !valid_extent(grid_half_extent_m) {
        return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
            family.family_id,
        ));
    }
    let cell_count = usize::from(settings.cells_per_side);
    let suppressed_cells = if family.family_id.kind() == OrbitalFamilyKind::Circumbarycentric {
        let context = sweep_mask::SweepMaskContext {
            circumstellar_families,
            stars,
            frames,
            phase_samples: sweep_phase_samples,
            phase_samples_per_orbit: CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT,
            settings,
            maximum_planet_eccentricity,
            grid_half_extent_m,
        };
        Some(sweep_mask::barycentric_sweep_mask(family, &context)?)
    } else {
        None
    };
    let mut cells = Vec::with_capacity(cell_count * cell_count);
    let cell_width_m = (2.0 * grid_half_extent_m) / f64::from(settings.cells_per_side);

    for iy in 0..cell_count {
        let y_m = -grid_half_extent_m + (iy as f64 + 0.5) * cell_width_m;
        for ix in 0..cell_count {
            let x_m = -grid_half_extent_m + (ix as f64 + 0.5) * cell_width_m;
            let radius_m = x_m.hypot(y_m);
            let stable_circular_reference_radius = range.min <= radius_m && radius_m <= range.max;
            let suppressed_by_circumstellar_sweep = suppressed_cells
                .as_ref()
                .is_some_and(|mask| mask[iy * cell_count + ix]);
            let mean_flux_earth = if suppressed_by_circumstellar_sweep {
                None
            } else {
                flux::mean_circular_orbit_flux_earth(
                    center,
                    plane,
                    radius_m,
                    phase_samples,
                    stellar_sources,
                )
            };
            let within_flux_range = mean_flux_earth.is_some_and(|mean_flux| {
                settings.min_mean_flux_earth <= mean_flux
                    && mean_flux <= settings.max_mean_flux_earth
            });
            cells.push(HabitabilityCell {
                mean_flux_earth,
                stable_circular_reference_radius,
                within_flux_range,
                suppressed_by_circumstellar_sweep,
            });
        }
    }

    Ok(OrbitalFamilyScreen {
        id: family.family_id,
        plane_reference: family.plane_reference,
        stable_semi_major_axis_range_m: range,
        grid_half_extent_m,
        cells,
    })
}

/// Estimates a square extent that contains the visible radial phase-averaged flux band.
fn flux_visible_extent_m(
    center: FamilyCenter,
    plane: grid::PlaneProjection,
    stellar_sources: &[StellarSource],
    phase_samples: &[PhaseSnapshot],
    settings: HabitabilityScreenSettings,
    orbital_extent_m: f64,
) -> Result<f64, HabitabilityScreenGenerationError> {
    if settings.min_mean_flux_earth <= 0.0 {
        // A zero lower bound has no finite outer flux contour; retain the orbital support extent.
        return Ok(orbital_extent_m);
    }

    let Some(outer_bound_m) = flux::outer_flux_bound_m(
        center,
        phase_samples,
        stellar_sources,
        settings.min_mean_flux_earth,
    )?
    else {
        return Ok(orbital_extent_m);
    };
    let radial_search_limit_m = outer_bound_m;
    if !radial_search_limit_m.is_finite() || radial_search_limit_m <= orbital_extent_m {
        return Ok(orbital_extent_m);
    }

    let log_start_m = orbital_extent_m.ln();
    let log_end_m = radial_search_limit_m.ln();
    let log_step = (log_end_m - log_start_m) / (RADIAL_EXTENT_SAMPLES - 1) as f64;
    // Dimensionless step ratio maps one sampled physical radius in metres to the next.
    let radial_step_ratio = log_step.exp();
    let mut outer_flux_radius_m = orbital_extent_m;

    for radius_index in 0..RADIAL_EXTENT_SAMPLES {
        let radius_m = (log_start_m + log_step * radius_index as f64).exp();
        let mean_flux_earth = flux::mean_circular_orbit_flux_earth(
            center,
            plane,
            radius_m,
            phase_samples,
            stellar_sources,
        );
        if mean_flux_earth.is_some_and(|flux| flux >= settings.min_mean_flux_earth) {
            outer_flux_radius_m = outer_flux_radius_m.max(radius_m);
        }
    }

    Ok(orbital_extent_m.max(outer_flux_radius_m * radial_step_ratio * GRID_EXTENT_SAFETY_MARGIN))
}

fn family_center(
    family_id: OrbitalFamilyId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<FamilyCenter, HabitabilityScreenGenerationError> {
    let center = match family_id {
        OrbitalFamilyId::Circumstellar { host } => stars
            .iter()
            .position(|star| star.id == host)
            .map(FamilyCenter::Star),
        OrbitalFamilyId::Circumbarycentric { frame } => frames
            .iter()
            .position(|candidate| candidate.id == frame)
            .map(FamilyCenter::Frame),
    };
    center.ok_or(HabitabilityScreenGenerationError::MissingFamilyCenter(
        family_id,
    ))
}

fn valid_extent(extent_m: f64) -> bool {
    extent_m.is_finite() && extent_m > 0.0
}
