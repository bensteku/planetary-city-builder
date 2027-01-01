use bevy::{ecs::system::In, prelude::World};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::actions::ACTION_SCHEMA_VERSION;
use super::rejected;
use crate::universe::{
    DEFAULT_GLOBAL_SYSTEM_COUNT, GeneratedSystemMetadata, GlobalUniverse,
    MAX_GLOBAL_GENERATION_WORK_UNITS, MAX_GLOBAL_RETAINED_RECORD_BYTES, MAX_GLOBAL_SYSTEM_COUNT,
    MAX_SYSTEM_POSITION_PLANE_TILT_RAD, SYSTEM_POSITION_DISTRIBUTION_VERSION,
    SYSTEM_POSITION_LONG_AXIS_STARFIELD_XYZ, SYSTEM_POSITION_SEMI_AXIS_FACTORS,
    system_position_distribution_rotation,
};

const DEFAULT_CATALOG_COUNT: u16 = 32;
pub(super) const MAX_CATALOG_QUERY_COUNT: u16 = 128;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlobalUniverseRequest {
    schema_version: u32,
    #[serde(default = "default_catalog_count")]
    catalog_count: u16,
    #[serde(default)]
    catalog_start: u32,
}

pub(super) fn inspect_global_universe(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: GlobalUniverseRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => {
            return Ok(rejected(&format!(
                "invalid global-universe request: {error}"
            )));
        }
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if !(1..=MAX_CATALOG_QUERY_COUNT).contains(&request.catalog_count) {
        return Ok(rejected(&format!(
            "catalog_count must be from 1 through {MAX_CATALOG_QUERY_COUNT}"
        )));
    }

    let Some(universe) = world.get_resource::<GlobalUniverse>() else {
        return Ok(rejected("global universe state is not installed"));
    };
    if request.catalog_start as usize > universe.system_count() {
        return Ok(rejected(&format!(
            "catalog_start {} is past the catalog size {}",
            request.catalog_start,
            universe.system_count()
        )));
    }

    let systems = universe
        .systems()
        .skip(request.catalog_start as usize)
        .take(usize::from(request.catalog_count))
        .map(|record| {
            let system = record.system();
            let localization = record.localization();
            json!({
                "system_id": record.id().0,
                "name": system.name,
                "seed": system.seed,
                "generator_version": system.generator_version,
                "localization": {
                    "position_m": [
                        localization.position_m().x_m,
                        localization.position_m().y_m,
                        localization.position_m().z_m
                    ],
                    "system_to_starfield_rotation_xyzw": [
                        localization.system_to_starfield_rotation().x,
                        localization.system_to_starfield_rotation().y,
                        localization.system_to_starfield_rotation().z,
                        localization.system_to_starfield_rotation().w
                    ]
                },
                "system_local": {
                    "body_count": system.bodies.len(),
                    "orbital_frame_count": system.frames.len(),
                    "body_ids": system.bodies.iter().map(|body| body.id.to_string()).collect::<Vec<_>>(),
                    "body_names": system.bodies.iter().map(|body| body.name.as_str()).collect::<Vec<_>>(),
                    "orbital_frame_ids": system.frames.iter().map(|frame| json!({
                        "system_id": frame.id.system.0,
                        "index": frame.id.index
                    })).collect::<Vec<_>>()
                }
            })
        })
        .collect::<Vec<_>>();
    let active_system = world.get_resource::<GeneratedSystemMetadata>();
    let active_system_id = active_system.map(|metadata| metadata.id.0);
    let active_system_name = active_system.map(|metadata| metadata.name.as_str());
    let starfield = universe.starfield();
    let sol_to_origin = starfield.origin_placement.sol_to_origin_m;
    let playable_region = universe.playable_region_placement().earth_to_center_m();
    let resource_estimate = universe
        .settings()
        .resource_estimate()
        .expect("installed global universe settings have passed validation");
    let region_rotation = system_position_distribution_rotation(universe.world_seed());

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "world_seed": universe.world_seed(),
        "generator_version": universe.generator_version(),
        "system_position_distribution": {
            "version": SYSTEM_POSITION_DISTRIBUTION_VERSION,
            "semi_axis_factors_xyz": SYSTEM_POSITION_SEMI_AXIS_FACTORS,
            "base_long_axis_starfield_xyz": SYSTEM_POSITION_LONG_AXIS_STARFIELD_XYZ,
            "region_to_starfield_rotation_xyzw": [
                region_rotation.x,
                region_rotation.y,
                region_rotation.z,
                region_rotation.w
            ],
            "maximum_galactic_plane_tilt_rad": MAX_SYSTEM_POSITION_PLANE_TILT_RAD
        },
        "settings": universe.settings(),
        "limits": {
            "default_system_count": DEFAULT_GLOBAL_SYSTEM_COUNT,
            "hard_maximum_system_count": MAX_GLOBAL_SYSTEM_COUNT,
            "estimated_retained_record_bytes": MAX_GLOBAL_RETAINED_RECORD_BYTES,
            "deterministic_work_units": MAX_GLOBAL_GENERATION_WORK_UNITS
        },
        "resource_estimate": {
            "estimated_retained_record_bytes": resource_estimate.estimated_retained_record_bytes,
            "deterministic_work_units": resource_estimate.deterministic_work_units
        },
        "playable_region_placement": {
            "earth_to_center_m": [
                playable_region.x_m,
                playable_region.y_m,
                playable_region.z_m
            ]
        },
        "starfield": {
            "seed": starfield.seed,
            "generator_version": starfield.generator_version,
            "source_count": starfield.synthetic_stars.len(),
            "fixture_count": starfield.fixtures.len(),
            "origin_placement": {
                "sol_to_origin_m": [
                    sol_to_origin.x_m,
                    sol_to_origin.y_m,
                    sol_to_origin.z_m
                ]
            }
        },
        "active_system_id": active_system_id,
        "active_system_name": active_system_name,
        "catalog": {
            "start": request.catalog_start,
            "total_system_count": universe.system_count(),
            "systems": systems
        }
    }))
}

fn default_catalog_count() -> u16 {
    DEFAULT_CATALOG_COUNT
}

#[cfg(test)]
mod tests;
