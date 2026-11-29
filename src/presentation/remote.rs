use std::path::{Component, Path, PathBuf};

use bevy::{
    app::App,
    ecs::system::In,
    prelude::{Transform, With, World},
    remote::{
        RemoteMethods, RemotePlugin,
        http::{DEFAULT_ADDR, DEFAULT_PORT, RemoteHttpPlugin},
    },
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{PrimaryWindow, Window},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::universe::{BodyRecord, GeneratedSystemMetadata, OrbitalFrameRecord, SandboxClock};

use super::{
    DisplayScale,
    actions::{ACTION_SCHEMA_VERSION, ActionQueue, ActionRequest, ScenarioRequest},
    navigation::{NavigationMode, NavigationState},
    scene::{CloudWindSpeedMultiplier, PresentationState, RegenerationDiagnostics, SystemCamera},
};

const GAME_METHODS: [&str; 6] = [
    "game.describe",
    "game.action",
    "game.run_scenario",
    "game.command_status",
    "game.inspect",
    "game.capture",
];

/// Add the loopback BRP HTTP transport with only the versioned game methods enabled.
pub fn install_http_control(app: &mut App) {
    app.add_plugins(
        RemotePlugin::default()
            .with_method_main("game.describe", describe)
            .with_method_main("game.action", submit_action)
            .with_method_main("game.run_scenario", run_scenario)
            .with_method_main("game.command_status", command_status)
            .with_method_main("game.inspect", inspect_scene)
            .with_method_main("game.capture", capture_scene),
    );

    // Bevy's default BRP plugin includes general ECS reads and writes. Keep only the
    // game-action surface before starting either HTTP listener.
    let main_world = app.world_mut();
    let current_methods = main_world.resource::<RemoteMethods>();
    let mut allowed_methods = RemoteMethods::new();
    for method in GAME_METHODS {
        if let Some(&handler) = current_methods.get(method) {
            allowed_methods.insert(method, handler);
        }
    }
    main_world.insert_resource(allowed_methods);

    if let Some(render_app) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render_app.insert_resource(RemoteMethods::new());
    }

    app.add_plugins(
        RemoteHttpPlugin::default()
            .with_address(DEFAULT_ADDR)
            .with_port(DEFAULT_PORT),
    );
}

fn describe(In(_params): In<Option<Value>>) -> Result<Value, bevy::remote::BrpError> {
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
                "result": "read-only scene, generation provenance, physical values, overrides, spin and orbit data"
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
            "spin.pole_system": "unit vector in the system reference frame"
        },
        "regenerate_system": {
            "seed": "u64; deterministic with the same normalized config and generator version",
            "config": "GenerationConfig with profile_weights, optional physical overrides, and gas_giant_appearance controls"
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

fn run_scenario(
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

fn submit_action(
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

fn command_status(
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectRequest {
    schema_version: u32,
}

fn inspect_scene(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: InspectRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid inspect request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }

    let viewport = {
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.iter(world).next().map(|window| {
            let size = window.physical_size();
            [size.x, size.y]
        })
    };
    let camera_transform = {
        let mut cameras = world.query_filtered::<&Transform, With<SystemCamera>>();
        cameras.iter(world).next().copied()
    };
    let navigation = world.resource::<NavigationState>();
    let display_scale = world.resource::<DisplayScale>();
    let clock = world.resource::<SandboxClock>();
    let cloud_wind_speed_multiplier = world.resource::<CloudWindSpeedMultiplier>();
    let queue = world.resource::<ActionQueue>();
    let ambient_light = world.resource::<bevy::prelude::GlobalAmbientLight>();
    let presentation = world.resource::<PresentationState>();
    let metadata = world.resource::<GeneratedSystemMetadata>();
    let regeneration = world.resource::<RegenerationDiagnostics>();
    let bodies: Vec<_> = presentation
        .bodies
        .iter()
        .enumerate()
        .filter_map(|(index, body)| {
            let record = world.get::<BodyRecord>(body.domain_entity)?;
            let storm_features_body_local: Vec<_> = body
                .appearance
                .features
                .iter()
                .take(body.appearance.storm_count)
                .enumerate()
                .map(|(storm_index, feature)| {
                    let profile = body.appearance.storm_profiles[storm_index];
                    let flow = body.appearance.storm_flow_profiles[storm_index];
                    json!({
                        "unit_direction": [feature.x, feature.y, feature.z],
                        "angular_radius_rad": feature.w,
                        "aspect_ratio": profile.x * profile.x,
                        "edge_softness": profile.y,
                        "edge_irregularity": profile.z,
                        "prominence": profile.w,
                        "signed_circulation_harmonic": flow.x,
                        "circulation_strength": flow.y,
                        "white_trail_strength": flow.z,
                        "white_core_strength": flow.w
                    })
                })
                .collect();
            Some(json!({
                "id": body.body_id,
                "parent_id": record.parent,
                "parent_frame_id": record.parent_frame,
                "kind": record.kind.as_str(),
                "display_position": presentation.display_positions.get(index).map(|position| [position.x, position.y, position.z]),
                "physical_position_m": presentation.physical_positions_m.get(index).map(|position| position.to_array()),
                "display_radius": presentation.display_radii.get(index),
                "mass_kg": record.mass_kg,
                "mass_is_override": record.mass_is_override,
                "radius_m": record.radius_m,
                "radius_is_override": record.radius_is_override,
                "surface_gravity_m_s2": record.surface_gravity_m_s2(),
                "luminosity_w": record.luminosity_w,
                "luminosity_is_override": record.luminosity_is_override,
                "appearance": {
                    "version": body.appearance.version,
                    "seed": body.appearance.seed,
                    "profile": body.appearance.profile,
                    "base_color_srgb": body.appearance.base_color_srgb,
                    "accent_color_srgb": body.appearance.accent_color_srgb,
                    "storm_color_srgb": body.appearance.storm_color_srgb,
                    "storm_colors_srgb": body.appearance.storm_colors_srgb,
                    "has_major_storm": body.appearance.has_major_storm,
                    "storm_features_body_local": storm_features_body_local,
                    "band_palette_srgb": body.appearance.band_palette_srgb,
                    "band_traits": body.appearance.band_traits,
                    "jet_speed_multipliers": body.appearance.jet_speed_multipliers,
                    "irradiation_factor": body.appearance.irradiation_factor,
                    "band_strength": body.appearance.band_strength,
                    "band_count": body.appearance.band_count,
                    "turbulence_strength": body.appearance.turbulence_strength,
                    "storm_strength": body.appearance.storm_strength,
                    "storm_count": body.appearance.storm_count,
                    "cloud_relief_strength": body.appearance.cloud_relief_strength,
                    "cloud_wind_speed_m_s": body.appearance.cloud_wind_speed_m_s,
                    "cloud_wind_shear": body.appearance.cloud_wind_shear,
                    "cloud_fine_turnover_multiplier": body.appearance.cloud_fine_turnover_multiplier,
                    "crater_strength": body.appearance.crater_strength,
                    "crater_count": body.appearance.crater_count,
                    "noise_strength": body.appearance.noise_strength,
                    "temporary_relief_strength": body.appearance.relief_strength
                },
                "presentation_illumination_gain": body.lighting_gain,
                "spin": record.spin,
                "spin_orientation_system_xyzw": record.spin.orientation_at_seconds(clock.elapsed_seconds()).map(|rotation| [rotation.x, rotation.y, rotation.z, rotation.w]),
                "spin_is_override": record.spin_is_override,
                "orbit": record.orbit,
                "orbit_is_override": record.orbit_is_override,
            }))
        })
        .collect();
    let frames: Vec<_> = presentation
        .frames
        .iter()
        .enumerate()
        .filter_map(|(index, frame)| {
            let record = world.get::<OrbitalFrameRecord>(frame.domain_entity)?;
            Some(json!({
                "id": record.id,
                "parent_frame_id": record.parent_frame,
                "mass_kg": record.mass_kg,
                "relative_orbit": record.relative_orbit,
                "relative_orbit_is_override": record.relative_orbit_is_override,
                "orbit": record.orbit,
                "orbit_is_override": record.orbit_is_override,
                "physical_position_m": presentation.frame_physical_positions_m.get(index).map(|position| position.to_array()),
            }))
        })
        .collect();

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "navigation": {
            "mode": navigation_mode_name(navigation.mode),
            "selected_body_id": navigation.selected_body,
            "camera": {
                "target": [navigation.pose.target.x, navigation.pose.target.y, navigation.pose.target.z],
                "yaw_rad": navigation.pose.yaw_rad,
                "pitch_rad": navigation.pose.pitch_rad,
                "distance": navigation.pose.distance,
                "world_transform": camera_transform.map(|transform| json!({
                    "position": transform.translation.to_array(),
                    "rotation_xyzw": transform.rotation.to_array(),
                    "forward": transform.forward().as_vec3().to_array(),
                    "up": transform.up().as_vec3().to_array()
                }))
            },
            "viewport_physical_px": viewport
        },
        "scale": {
            "mode": display_scale.mode(),
            "physical_blend": display_scale.blend()
        },
        "clock": {
            "elapsed_seconds": clock.elapsed_seconds(),
            "time_scale": clock.time_scale(),
            "paused": clock.is_paused()
        },
        "presentation": {
            "cloud_wind_speed_multiplier": cloud_wind_speed_multiplier.multiplier()
        },
        "ambient_light": {
            "color_srgb": [
                ambient_light.color.to_srgba().red,
                ambient_light.color.to_srgba().green,
                ambient_light.color.to_srgba().blue
            ],
            "brightness": ambient_light.brightness
        },
        "commands": {"pending": queue.pending_count()},
        "system": {
            "id": metadata.id,
            "seed": metadata.seed,
            "generator_version": metadata.generator_version,
            "generation_config": metadata.config,
            "effective_generation_config": metadata.resolved_config,
        },
        "regeneration_diagnostics": {
            "generation_ms": regeneration.generation_ms,
            "replacement_ms": regeneration.replacement_ms,
            "previous_body_count": regeneration.previous_body_count,
            "current_body_count": regeneration.current_body_count,
            "previous_frame_count": regeneration.previous_frame_count,
            "current_frame_count": regeneration.current_frame_count,
            "reclaimed_material_count": regeneration.reclaimed_material_count
        },
        "orbital_frames": frames,
        "bodies": bodies
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptureRequest {
    schema_version: u32,
    file_name: String,
}

fn capture_scene(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: CaptureRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid capture request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if !valid_capture_file_name(&request.file_name) {
        return Ok(rejected(
            "file_name must be a plain .png filename using only ASCII letters, digits, '.', '-' or '_'",
        ));
    }

    let directory = Path::new("captures");
    if let Err(error) = std::fs::create_dir_all(directory) {
        return Ok(rejected(&format!("could not create captures/: {error}")));
    }
    let path = PathBuf::from(directory).join(&request.file_name);
    world
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path.clone()));

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "status": "scheduled",
        "path": path.to_string_lossy()
    }))
}

fn valid_capture_file_name(file_name: &str) -> bool {
    if file_name.len() > 100
        || !file_name.ends_with(".png")
        || !file_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let mut components = Path::new(file_name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn rejected(message: &str) -> Value {
    json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "status": "rejected",
        "message": message
    })
}

fn unknown_status(request_id: &str) -> Value {
    json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "request_id": request_id,
        "status": "unknown"
    })
}

fn navigation_mode_name(mode: NavigationMode) -> &'static str {
    match mode {
        NavigationMode::Overview => "overview",
        NavigationMode::Focusing => "focusing",
        NavigationMode::Focused => "focused",
        NavigationMode::Returning => "returning",
    }
}
