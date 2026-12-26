use bevy::{ecs::system::In, prelude::World};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{actions::ACTION_SCHEMA_VERSION, scene::HabitabilityOverlayState};
use super::rejected;
use crate::universe::{HabitabilityScreenRuntime, OrbitalFamilyId};

pub(super) const MAX_HABITABILITY_QUERY_CELLS: usize = 1_024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HabitabilityRequest {
    schema_version: u32,
    family_id: OrbitalFamilyId,
    #[serde(default)]
    cell_start: usize,
    cell_count: usize,
}

pub(super) fn query_habitability(
    In(params): In<Option<Value>>,
    world: &World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: HabitabilityRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid habitability query: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if !(1..=MAX_HABITABILITY_QUERY_CELLS).contains(&request.cell_count) {
        return Ok(rejected(&format!(
            "cell_count must be in 1..={MAX_HABITABILITY_QUERY_CELLS}"
        )));
    }

    let screen_runtime = world.resource::<HabitabilityScreenRuntime>();
    let screen = screen_runtime.screen();
    let Some(family) = screen
        .families
        .iter()
        .find(|family| family.id == request.family_id)
    else {
        return Ok(rejected("family_id does not exist in the current screen"));
    };
    let cells_per_side = usize::from(screen.settings.cells_per_side);
    if cells_per_side == 0 {
        return Ok(rejected(
            "current habitability screen has an invalid grid resolution",
        ));
    }
    if request.cell_start > family.cells.len() {
        return Ok(rejected(
            "cell_start must not exceed the family's cell count",
        ));
    }

    let cell_end = request
        .cell_start
        .saturating_add(request.cell_count)
        .min(family.cells.len());
    let cell_width_m = 2.0 * family.grid_half_extent_m / cells_per_side as f64;
    let cells: Vec<_> = family.cells[request.cell_start..cell_end]
        .iter()
        .enumerate()
        .map(|(relative_index, cell)| {
            let index = request.cell_start + relative_index;
            let x_index = index % cells_per_side;
            let y_index = index / cells_per_side;
            let x_m = -family.grid_half_extent_m + (x_index as f64 + 0.5) * cell_width_m;
            let y_m = -family.grid_half_extent_m + (y_index as f64 + 0.5) * cell_width_m;
            json!({
                "index": index,
                "grid_x": x_index,
                "grid_y": y_index,
                "center_plane_offset_m": [x_m, y_m],
                "reference_orbit_radius_m": x_m.hypot(y_m),
                "mean_flux_earth": cell.mean_flux_earth,
                "stable_circular_reference_radius": cell.stable_circular_reference_radius,
                "within_flux_range": cell.within_flux_range,
                "suppressed_by_circumstellar_sweep": cell.suppressed_by_circumstellar_sweep,
                "potentially_habitable": cell.is_potentially_habitable()
            })
        })
        .collect();
    let overlay = world.resource::<HabitabilityOverlayState>();

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "overlay_enabled": overlay.is_enabled(),
        "algorithm_version": screen.algorithm_version,
        "generation_freshness": screen_runtime.freshness().as_str(),
        "family": {
            "id": family.id,
            "plane_reference": family.plane_reference,
            "grid_half_extent_m": family.grid_half_extent_m,
            "grid_extent_m": [2.0 * family.grid_half_extent_m, 2.0 * family.grid_half_extent_m],
            "cells_per_side": screen.settings.cells_per_side,
            "stable_semi_major_axis_range_m": family.stable_semi_major_axis_range_m,
            "mean_flux_units": "Earth-equivalent bolometric flux",
            "mean_flux_range_earth": [
                screen.settings.min_mean_flux_earth,
                screen.settings.max_mean_flux_earth
            ],
            "mean_flux_sampling": "stellar-phase average of the analytic mean over the full circular reference orbit at each cell radius",
            "heatmap_color_scale": "green passes stability and flux with stronger saturation/opacity near the flux-band midpoint; yellow passes stability only and fades by log1p flux distance; red passes flux only and fades by physical distance to the stable annulus; cells failing both or suppressed by a circumstellar sweep are transparent",
            "stellar_phase_samples": screen.settings.stellar_phase_samples,
            "circumstellar_sweep_margin_fraction": crate::universe::CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION,
            "circumstellar_sweep_phase_samples_per_orbit": crate::universe::CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT,
            "cell_total": family.cells.len()
        },
        "cell_slice": {
            "start": request.cell_start,
            "returned": cells.len(),
            "total": family.cells.len(),
            "next_start": (cell_end < family.cells.len()).then_some(cell_end)
        },
        "cells": cells
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{
        HabitabilityCell, HabitabilityScreen, HabitabilityScreenSettings, OrbitalFamilyScreen,
        SystemId, ValueRange,
    };

    fn test_world() -> World {
        let family_id = OrbitalFamilyId::Circumstellar {
            host: crate::universe::BodyId::star(SystemId(7)),
        };
        let mut world = World::new();
        world.insert_resource(HabitabilityScreenRuntime::new(HabitabilityScreen {
            algorithm_version: crate::universe::HABITABILITY_SCREEN_ALGORITHM_VERSION,
            settings: HabitabilityScreenSettings {
                cells_per_side: 8,
                ..HabitabilityScreenSettings::default()
            },
            families: vec![OrbitalFamilyScreen {
                id: family_id,
                plane_reference: None,
                stable_semi_major_axis_range_m: ValueRange::new(1.0, 8.0),
                grid_half_extent_m: 8.0,
                cells: vec![
                    HabitabilityCell {
                        mean_flux_earth: Some(1.0),
                        stable_circular_reference_radius: true,
                        within_flux_range: true,
                        suppressed_by_circumstellar_sweep: false,
                    };
                    64
                ],
            }],
            planet_assessments: Vec::new(),
        }));
        world.insert_resource(HabitabilityOverlayState::default());
        world
    }

    fn family_id_json() -> Value {
        serde_json::to_value(OrbitalFamilyId::Circumstellar {
            host: crate::universe::BodyId::star(SystemId(7)),
        })
        .expect("family id is JSON-safe")
    }

    #[test]
    fn query_returns_only_the_requested_bounded_row_major_slice() {
        let world = test_world();
        let result = query_habitability(
            In(Some(json!({
                "schema_version": ACTION_SCHEMA_VERSION,
                "family_id": family_id_json(),
                "cell_start": 9,
                "cell_count": 3
            }))),
            &world,
        )
        .expect("query succeeds");
        assert_eq!(result["cell_slice"]["returned"], 3);
        assert_eq!(result["cell_slice"]["next_start"], 12);
        assert_eq!(result["cells"][0]["index"], 9);
        assert_eq!(result["cells"][0]["grid_x"], 1);
        assert_eq!(result["cells"][0]["grid_y"], 1);
        assert_eq!(result["cells"][0]["potentially_habitable"], true);
        assert_eq!(result["overlay_enabled"], false);
        assert_eq!(
            result["family"]["heatmap_color_scale"],
            "green passes stability and flux with stronger saturation/opacity near the flux-band midpoint; yellow passes stability only and fades by log1p flux distance; red passes flux only and fades by physical distance to the stable annulus; cells failing both or suppressed by a circumstellar sweep are transparent"
        );
    }

    #[test]
    fn query_rejects_wrong_schema_and_cell_count_over_the_limit() {
        let world = test_world();
        for request in [
            json!({
                "schema_version": ACTION_SCHEMA_VERSION - 1,
                "family_id": family_id_json(),
                "cell_count": 1
            }),
            json!({
                "schema_version": ACTION_SCHEMA_VERSION,
                "family_id": family_id_json(),
                "cell_count": MAX_HABITABILITY_QUERY_CELLS + 1
            }),
        ] {
            let result = query_habitability(In(Some(request)), &world).expect("query is rejected");
            assert_eq!(result["status"], "rejected");
        }
    }
}
