use super::super::super::model::{
    BodyRecord, HabitabilityCell, HabitabilityScreenSettings, OrbitalFamilyId, OrbitalFamilyScreen,
    OrbitalFrameRecord,
};
use super::super::planet_zones::PlanetOrbitParent;
use super::flux::{self, StellarSource};
use super::phase::PhaseSnapshot;
use super::{FamilyCenter, HabitabilityScreenGenerationError, grid};

pub(super) fn build_family_grid(
    family: &PlanetOrbitParent,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    stellar_sources: &[StellarSource],
    phase_samples: &[PhaseSnapshot],
    settings: HabitabilityScreenSettings,
    maximum_planet_eccentricity: f64,
) -> Result<OrbitalFamilyScreen, HabitabilityScreenGenerationError> {
    // This dimensionless excursion factor maps allowed physical semimajor-axis metres to
    // physical apoapsis metres, covering the largest generated eccentric-orbit excursion.
    let grid_half_extent_m = family.radius_range_m.max * (1.0 + maximum_planet_eccentricity);
    let range = family.radius_range_m;
    if !valid_extent(grid_half_extent_m)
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
    let cell_count = usize::from(settings.cells_per_side);
    let mut cells = Vec::with_capacity(cell_count * cell_count);
    let cell_width_m = (2.0 * grid_half_extent_m) / f64::from(settings.cells_per_side);

    for iy in 0..cell_count {
        let y_m = -grid_half_extent_m + (iy as f64 + 0.5) * cell_width_m;
        for ix in 0..cell_count {
            let x_m = -grid_half_extent_m + (ix as f64 + 0.5) * cell_width_m;
            let radius_m = x_m.hypot(y_m);
            let stable_circular_reference_radius = range.min <= radius_m && radius_m <= range.max;
            let plane_offset_m = grid::plane_offset(family.plane_reference, x_m, y_m);
            let mean_flux_earth =
                flux::mean_flux_earth(center, plane_offset_m, phase_samples, stellar_sources);
            let within_flux_range = mean_flux_earth.is_some_and(|mean_flux| {
                settings.min_mean_flux_earth <= mean_flux
                    && mean_flux <= settings.max_mean_flux_earth
            });
            cells.push(HabitabilityCell {
                mean_flux_earth,
                stable_circular_reference_radius,
                within_flux_range,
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
