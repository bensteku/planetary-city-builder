use bevy::{
    app::App,
    remote::{
        RemoteMethods, RemotePlugin,
        http::{DEFAULT_ADDR, DEFAULT_PORT, RemoteHttpPlugin},
    },
};
use serde_json::{Value, json};

use self::{
    capture::capture_scene,
    commands::{command_status, describe, run_scenario, submit_action},
    global_universe::{MAX_CATALOG_QUERY_COUNT, inspect_global_universe},
    habitability::query_habitability,
    inspection::inspect_scene,
    interstellar_markers::{MAX_MARKER_QUERY_COUNT, query_interstellar_markers},
    mesh_diagnostics::minor_body_render_mesh_diagnostic,
    performance::inspect_performance,
};
use super::{actions::ACTION_SCHEMA_VERSION, navigation::NavigationMode};

mod capture;
mod commands;
mod global_universe;
mod habitability;
mod inspection;
mod interstellar_markers;
mod mesh_diagnostics;
mod performance;

pub(super) const MAX_HABITABILITY_QUERY_CELLS: usize = habitability::MAX_HABITABILITY_QUERY_CELLS;
pub(super) const MAX_GLOBAL_CATALOG_QUERY_COUNT: u16 = MAX_CATALOG_QUERY_COUNT;

const GAME_METHODS: [&str; 10] = [
    "game.describe",
    "game.action",
    "game.run_scenario",
    "game.command_status",
    "game.inspect",
    "game.universe",
    "game.markers",
    "game.habitability",
    "game.performance",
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
            .with_method_main("game.universe", inspect_global_universe)
            .with_method_main("game.markers", query_interstellar_markers)
            .with_method_main("game.habitability", query_habitability)
            .with_method_main("game.performance", inspect_performance)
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
