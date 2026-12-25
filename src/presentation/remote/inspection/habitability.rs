use serde_json::{Value, json};

use crate::presentation::scene::HabitabilityOverlayState;
use crate::universe::HabitabilityScreenRuntime;

pub(super) fn habitability_inspection_json(
    runtime: &HabitabilityScreenRuntime,
    overlay: &HabitabilityOverlayState,
) -> Value {
    let screen = runtime.screen();
    let families: Vec<_> = screen
        .families
        .iter()
        .map(|family| {
            let potentially_habitable_cells = family
                .cells
                .iter()
                .filter(|cell| cell.is_potentially_habitable())
                .count();
            json!({
                "id": family.id,
                "stable_semi_major_axis_range_m": family.stable_semi_major_axis_range_m,
                "grid_half_extent_m": family.grid_half_extent_m,
                "grid_extent_m": [2.0 * family.grid_half_extent_m, 2.0 * family.grid_half_extent_m],
                "cells_per_side": screen.settings.cells_per_side,
                "cell_total": family.cells.len(),
                "potentially_habitable_cell_count": potentially_habitable_cells
            })
        })
        .collect();
    let planet_assessments: Vec<_> = screen
        .planet_assessments
        .iter()
        .map(|assessment| {
            json!({
                "planet_id": assessment.planet_id,
                "family_id": assessment.family_id,
                "stable_family_orbit": assessment.stable_family_orbit,
                "orbit_flux_coverage": assessment.orbit_flux_coverage
            })
        })
        .collect();

    json!({
        "overlay_enabled": overlay.is_enabled(),
        "algorithm_version": screen.algorithm_version,
        "generation_freshness": runtime.freshness().as_str(),
        "generation_error": runtime.failure(),
        "settings": {
            "cells_per_side": screen.settings.cells_per_side,
            "stellar_phase_samples": screen.settings.stellar_phase_samples,
            "mean_flux_units": "Earth-equivalent bolometric flux",
            "mean_flux_range_earth": [
                screen.settings.min_mean_flux_earth,
                screen.settings.max_mean_flux_earth
            ]
        },
        "families": families,
        "planet_assessments": planet_assessments
    })
}
