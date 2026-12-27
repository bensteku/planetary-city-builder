use std::collections::HashSet;

use super::super::model::{
    BodyKind, GeneratedSystem, HABITABILITY_SCREEN_ALGORITHM_VERSION, HabitabilityCell,
    OrbitalFamilyId, OrbitalFamilyKind,
};

pub(super) fn validate_habitability_screen(system: &GeneratedSystem) -> Result<(), String> {
    let screen = &system.habitability_screen;
    if screen.algorithm_version != HABITABILITY_SCREEN_ALGORITHM_VERSION {
        return Err(format!(
            "unsupported habitability-screen algorithm version {}",
            screen.algorithm_version
        ));
    }
    screen
        .settings
        .validate()
        .map_err(|error| format!("invalid habitability-screen settings: {error}"))?;
    if screen.settings != system.config.habitability_screen
        || screen.settings != system.resolved_config.habitability_screen
    {
        return Err("habitability-screen settings do not match generation provenance".to_owned());
    }

    let side = usize::from(screen.settings.cells_per_side);
    let expected_cell_count = side * side;
    let mut family_ids = HashSet::with_capacity(screen.families.len());
    for family in &screen.families {
        if !family_ids.insert(family.id) {
            return Err(format!("duplicate habitability family {:?}", family.id));
        }
        if !family_exists(system, family.id) {
            return Err(format!(
                "habitability family {:?} has no matching stellar host",
                family.id
            ));
        }
        let range = family.stable_semi_major_axis_range_m;
        if !range.min.is_finite()
            || !range.max.is_finite()
            || range.min <= 0.0
            || range.max < range.min
            || !family.grid_half_extent_m.is_finite()
            || family.grid_half_extent_m < range.max
            || family
                .plane_reference
                .is_some_and(|orbit| !orbit.is_valid())
            || family.cells.len() != expected_cell_count
        {
            return Err(format!(
                "habitability family {:?} has invalid geometry or cell count",
                family.id
            ));
        }
        validate_cells(
            family.id,
            family.cells.as_slice(),
            range,
            family.grid_half_extent_m,
            side,
            screen.settings.min_mean_flux_earth,
            screen.settings.max_mean_flux_earth,
        )?;
    }

    let planet_ids = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .map(|body| body.id)
        .collect::<HashSet<_>>();
    if screen.planet_assessments.len() != planet_ids.len() {
        return Err("habitability assessments do not cover every generated planet".to_owned());
    }
    let mut assessed_planets = HashSet::with_capacity(screen.planet_assessments.len());
    for assessment in &screen.planet_assessments {
        if assessment.planet_id.system != system.id
            || !planet_ids.contains(&assessment.planet_id)
            || !assessed_planets.insert(assessment.planet_id)
            || !family_ids.contains(&assessment.family_id)
        {
            return Err(format!(
                "habitability assessment for {} has invalid identity or family",
                assessment.planet_id
            ));
        }
        match (
            assessment.stable_family_orbit,
            assessment.orbit_flux_coverage,
        ) {
            (true, Some(coverage)) if coverage.is_finite() && (0.0..=1.0).contains(&coverage) => {}
            (false, None) => {}
            _ => {
                return Err(format!(
                    "habitability assessment for {} has an invalid stability or coverage result",
                    assessment.planet_id
                ));
            }
        }
    }
    Ok(())
}

fn family_exists(system: &GeneratedSystem, family_id: OrbitalFamilyId) -> bool {
    match family_id {
        OrbitalFamilyId::Circumstellar { host } => {
            host.system == system.id
                && system
                    .bodies
                    .iter()
                    .any(|body| body.id == host && body.kind.is_system_center())
        }
        OrbitalFamilyId::Circumbarycentric { frame } => {
            frame.system == system.id && system.frames.iter().any(|candidate| candidate.id == frame)
        }
    }
}

fn validate_cells(
    family_id: OrbitalFamilyId,
    cells: &[HabitabilityCell],
    range: super::super::model::ValueRange,
    extent_m: f64,
    side: usize,
    min_mean_flux_earth: f64,
    max_mean_flux_earth: f64,
) -> Result<(), String> {
    let cell_width_m = (2.0 * extent_m) / side as f64;
    for (index, cell) in cells.iter().enumerate() {
        let flux_in_range = match cell.mean_flux_earth {
            Some(flux) if flux.is_finite() && flux >= 0.0 => {
                min_mean_flux_earth <= flux && flux <= max_mean_flux_earth
            }
            None => false,
            Some(_) => {
                return Err(format!(
                    "habitability family {family_id:?} has a non-finite or negative flux cell"
                ));
            }
        };
        let ix = index % side;
        let iy = index / side;
        let x_m = -extent_m + (ix as f64 + 0.5) * cell_width_m;
        let y_m = -extent_m + (iy as f64 + 0.5) * cell_width_m;
        let radius_m = x_m.hypot(y_m);
        let stable_radius = range.min <= radius_m && radius_m <= range.max;
        if cell.within_flux_range != flux_in_range
            || cell.stable_circular_reference_radius != stable_radius
            || (cell.suppressed_by_circumstellar_sweep
                && (family_id.kind() != OrbitalFamilyKind::Circumbarycentric
                    || cell.mean_flux_earth.is_some()
                    || cell.within_flux_range))
        {
            return Err(format!(
                "habitability family {family_id:?} has inconsistent cell classifications"
            ));
        }
    }
    Ok(())
}
