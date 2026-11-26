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

use crate::universe::{BodyRecord, SandboxClock};

use super::{
    DisplayScale,
    actions::{ACTION_SCHEMA_VERSION, ActionQueue, ActionRequest, ScenarioRequest},
    navigation::{NavigationMode, NavigationState},
    scene::{PresentationState, SystemCamera},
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
                "result": "read-only scene and simulation state"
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
            "set_scale_mode", "pause_time", "resume_time", "set_simulation_time",
            "set_ambient_light"
        ]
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
    let queue = world.resource::<ActionQueue>();
    let ambient_light = world.resource::<bevy::prelude::GlobalAmbientLight>();
    let presentation = world.resource::<PresentationState>();
    let bodies: Vec<_> = presentation
        .bodies
        .iter()
        .enumerate()
        .filter_map(|(index, body)| {
            let record = world.get::<BodyRecord>(body.domain_entity)?;
            Some(json!({
                "id": body.body_id,
                "parent_id": record.parent,
                "kind": record.kind.as_str(),
                "display_position": presentation.display_positions.get(index).map(|position| [position.x, position.y, position.z]),
                "display_radius": presentation.display_radii.get(index),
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
        "ambient_light": {
            "color_srgb": [
                ambient_light.color.to_srgba().red,
                ambient_light.color.to_srgba().green,
                ambient_light.color.to_srgba().blue
            ],
            "brightness": ambient_light.brightness
        },
        "commands": {"pending": queue.pending_count()},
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
