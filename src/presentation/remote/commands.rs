use bevy::ecs::system::In;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::actions::{ACTION_SCHEMA_VERSION, ActionQueue, ActionRequest, ScenarioRequest};
use super::{rejected, unknown_status};

pub(super) fn describe(In(_params): In<Option<Value>>) -> Result<Value, bevy::remote::BrpError> {
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "methods": {
            "game.describe": {"params": {}, "result": "This document"},
            "game.action": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "request_id": "unique client string, 1-128 bytes",
                    "action": "versioned typed game action"
                },
                "result": "queued command receipt"
            },
            "game.run_scenario": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "scenario_id": "unique scenario string",
                    "steps": [{"wait_frames_before": 0, "action": "typed game action"}]
                },
                "result": "queued command receipts, one per step"
            },
            "game.command_status": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "request_id": "one string",
                    "request_ids": "or an array of up to 128 strings"
                },
                "result": "queued, completed, rejected, or unknown"
            },
            "game.inspect": {
                "params": {"schema_version": ACTION_SCHEMA_VERSION},
                "result": "read-only scene, generation provenance, physical values, overrides, spin, orbit, and ring generation outcomes/profiles"
            },
            "game.capture": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "file_name": "PNG file name saved under captures/"
                },
                "result": "screenshot capture scheduled"
            }
        },
        "actions": [
            "orbit_camera", "pan_camera", "zoom_camera", "focus_body",
            "return_to_overview", "clear_selection", "cycle_scale_mode",
            "cycle_simulation_speed", "cycle_cloud_wind_speed_multiplier",
            "set_scale_mode", "pause_time", "resume_time", "set_simulation_time",
            "set_ambient_light", "set_body_mass", "set_body_radius",
            "set_star_luminosity", "set_body_spin", "set_body_orbit",
            "set_frame_orbit", "set_frame_pair_orbit", "regenerate_system"
        ],
        "keyboard_shortcuts": {
            "S": "cycle visual scale mode",
            "T": "cycle simulation speed: stopped, real time, 1/32 default, 1/16 default, 1/8 default, 1/4 default, half default, default",
            "W": "cycle gas giant cloud wind multiplier: 1, 1.25, 1.5, 2, 2.5, 3, 4, 6, 8, 10, 20, 50, 100, 250, 500, 1000",
            "Space": "pause or resume without changing the selected speed"
        },
        "physical_units": {
            "mass_kg": "kilograms",
            "radius_m": "meters",
            "luminosity_w": "watts",
            "orbital_distances_m": "meters",
            "angles_rad": "radians",
            "spin.angular_speed_rad_s": "signed radians per second",
            "spin.phase_at_epoch_rad": "radians at simulation time zero",
            "spin.pole_system": "unit vector in the system reference frame",
            "ring.inner_radius_m and ring.outer_radius_m": "meters from the host center",
            "ring_presentation.display_inner_radius and display_outer_radius": "current display-space radii from the host center",
            "ring_presentation.projected_width_px and projected_grain_size_px": "estimated screen-space radial and grain sizes in physical pixels",
            "ring_presentation.parent_particle_size_px and child_particle_size_px": "estimated projected diameter for each procedural particle detail tier in physical pixels",
            "ring_presentation.parent_particle_weight and child_particle_weight": "dimensionless parent/child detail blend weights",
            "ring_presentation.procedural_particle_layer_active": "whether the seeded close-particle field has nonzero weight at the nearest annulus patch",
            "ring_presentation.view_plane_cosine": "absolute cosine between the camera direction and ring plane normal; 1 is face-on and 0 is edge-on",
            "ring_presentation.stellar_plane_incidence": "irradiance-weighted absolute cosine between stellar directions and the ring plane normal",
            "ring_presentation.shadow_source_count": "number of stellar sources used by analytic ring shadows and ringshine",
            "ring_presentation.ringshine_gain": "presentation-scaled ringshine gain before sector, optical-depth, shadow, and surface-angle terms",
            "ring.material_density_kg_m3": "kilograms per cubic meter",
            "ring.normal_optical_depth": "dimensionless normal optical depth",
            "ring.reference_mean_motion_rad_s": "radians per second, derived from host mass and ring radius"
        },
        "body_presentation_schema": {
            "bodies[].parent_shadow_enabled": "whether finite-star occultation by a rocky-planet or gas-giant parent is applied to this moon"
        },
        "ring_generation_schema": {
            "body_field": "bodies[].ring_generation",
            "null_for": "stars, rocky planets, and moons",
            "statuses": {
                "no_occurrence": "occurrence_probability and occurrence_draw; the draw did not pass the occurrence check",
                "no_stable_region": "occurrence provenance, sampled material and density, Roche/Hill radii, stable outer bound, and rejected radial interval",
                "generated": "occurrence provenance, forced flag, and profile"
            },
            "material_values": ["water_ice", "silicate_rock", "dusty_mix"],
            "profile_fields": {
                "seed": "u64 shader/profile seed",
                "version": "ring profile generator version",
                "inner_radius_m": "inner edge from the host center, meters",
                "outer_radius_m": "outer edge from the host center, meters",
                "roche_radius_m": "fluid Roche estimate for the host and material density, meters",
                "hill_radius_m": "Hill estimate using host pericenter and total stellar mass, meters",
                "stable_outer_bound_m": "conservative stable fraction of Hill radius, meters",
                "material": "bounded material family",
                "material_density_kg_m3": "sampled material density, kilograms per cubic meter",
                "color_srgb": "bounded RGB triplet",
                "normal_optical_depth": "dimensionless normal optical depth",
                "roughness": "dimensionless visual material control",
                "grain_scale_radial_fraction": "visual grain scale as a fraction of ring width",
                "clump_strength": "dimensionless visual clump control",
                "facet_slope_rad": "virtual facet slope in ring-local space; no geometric thickness",
                "gaps": "radial intervals with inner_fraction, outer_fraction, and residual_optical_depth",
                "phase_at_epoch_rad": "seeded phase in radians at simulation time zero",
                "reference_mean_motion_rad_s": "Keplerian angular speed at the geometric-mean ring radius"
            }
        },
        "ring_generation_settings": {
            "ring_system_probability": "overrides.ring_system_probability; finite value in 0..=1, default 0.35 per gas giant",
            "force_innermost_gas_giant_ring": "overrides.force_innermost_gas_giant_ring; boolean, default false; forces the smallest-semimajor-axis gas giant and errors if no stable profile can be generated"
        },
        "ring_presentation_schema": {
            "body_field": "bodies[].ring_presentation; null when no ring proxy exists",
            "lod_weights": {
                "distant": "filtered annulus contribution",
                "intermediate": "band-clumping contribution",
                "close": "local procedural-particle contribution at the nearest ring patch; the rest of the annulus remains on its current representation"
            },
            "close_detail_weight_at_nearest_ring_patch": "local near-field blend weight at the point on the annulus nearest the camera",
            "close_particle_size_px": "estimated procedural particle diameter in physical pixels at the nearest ring patch",
            "close_particle_tuning": {
                "site_spacing_scale": 0.42,
                "particle_diameter_scale": 0.90,
                "gap_center_site_occupancy_floor": 0.025,
                "gap_particle_visibility_floor": 0.30,
                "gap_density_response_power": 2.0,
                "gap_edge_filter_max_fraction_of_width": 0.125,
                "description": "The flat annulus mesh shades a seeded, ring-local jittered cell field directly in its fragment shader. Parent cells are spaced at 0.0078125 outer radii; the child field uses 0.202 of that spacing and blends in over a 5-8 px parent-particle diameter. Authored gap optical depth controls stochastic site occupancy, with a 2.5% floor and a 30% particle-visibility floor in gaps. Matching 0.65-1.8 host-radius and 1.5-3.5 px fades drive the local handoff. A cubic residual fades the annulus sooner, while stable cell-seeded activation staggers particle visibility across the boundary. Slightly stronger virtual normals and cap-facing shading add a small depth cue without extra sampling. The layer allocates no per-particle mesh, vertices, entities, or draw calls. Seeded positions and rotations are static in ring-local coordinates."
            },
            "close_patch_distance_display": "camera-to-nearest-annulus distance in display units",
            "close_layer_scope": "selection-independent. The existing flat annulus mesh shades a seeded particle field in its fragment shader; no per-particle mesh or draw batch is created. The cubic residual of the matching local camera-distance (0.65-1.8 host radii) and projected-size (1.5-3.5 px) fades removes annulus opacity sooner. Each particle's visibility eases in over a wider interval keyed by its stable cell seed, so the field does not end at one shared contour. The annulus reaches zero opacity where the particle field fully replaces it and fades back as particle coverage fades; the same ring remains smooth outside that local contribution.",
            "view_plane_cosine": "absolute camera/ring-plane cosine for interpreting edge-on captures",
            "stellar_plane_incidence": "irradiance-weighted light/ring-plane cosine; controls the ringshine incident-light approximation",
            "shadow_source_count": "active generated stellar sources evaluated by the analytic ring-shadow approximation",
            "ringshine_gain": "presentation-scaled ringshine gain; final per-pixel light also depends on visible ring sectors, optical depth, shadows, surface latitude, and terminator angle",
            "motion_detail_visibility": "current screen-space visibility after differential-shear filtering",
            "phase_at_inner_rad, phase_at_middle_rad, phase_at_outer_rad": "wrapped shader phases evaluated from sandbox time and host mass"
        },
        "regenerate_system": {
            "seed": "u64; deterministic with the same normalized config and generator version",
            "config": "GenerationConfig with profile_weights, optional physical overrides, ring_system_probability (0..=1; default 0.35 per gas giant), force_innermost_gas_giant_ring (boolean), and gas_giant_appearance controls"
        },
        "set_frame_pair_orbit": {
            "frame_id": "orbital frame whose two direct members form a barycentric pair",
            "orbit": "relative Kepler orbit of the pair; child barycentric orbits are derived from their masses"
        },
        "set_frame_orbit": {
            "frame_id": "nested frame whose barycenter has a parent frame",
            "orbit": "orbit of this frame's barycenter around its parent frame's barycenter; root frames have no such orbit"
        }
    }))
}

pub(super) fn run_scenario(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let scenario: ScenarioRequest = match serde_json::from_value(params) {
        Ok(scenario) => scenario,
        Err(error) => return Ok(rejected(&format!("invalid scenario: {error}"))),
    };
    match queue.submit_scenario(scenario) {
        Ok(steps) => Ok(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "status": "queued",
            "steps": steps
        })),
        Err(error) => Ok(rejected(&error)),
    }
}

pub(super) fn submit_action(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: ActionRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid action request: {error}"))),
    };
    match queue.submit(request) {
        Ok(result) => Ok(serde_json::to_value(result).expect("action result is JSON-safe")),
        Err(error) => Ok(rejected(&error)),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRequest {
    schema_version: u32,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    request_ids: Vec<String>,
}

pub(super) fn command_status(
    In(params): In<Option<Value>>,
    queue: bevy::prelude::Res<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: StatusRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid status request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if let Some(request_id) = request.request_id {
        return Ok(queue.status(&request_id).map_or_else(
            || unknown_status(&request_id),
            |result| serde_json::to_value(result).expect("action result is JSON-safe"),
        ));
    }
    if request.request_ids.is_empty() || request.request_ids.len() > 128 {
        return Ok(rejected(
            "provide request_id or request_ids containing 1 to 128 ids",
        ));
    }
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "results": request.request_ids.iter().map(|request_id| {
            queue.status(request_id).map_or_else(
                || unknown_status(request_id),
                |result| serde_json::to_value(result).expect("action result is JSON-safe"),
            )
        }).collect::<Vec<_>>()
    }))
}
