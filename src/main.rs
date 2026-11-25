use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};
use planetary_city_builder::{
    presentation::SystemScenePlugin,
    universe::{GenerationConfig, SystemId, generate_system, install_generated_system},
};

fn main() {
    let generated_system = generate_system(SystemId(1), 42, &GenerationConfig::default())
        .expect("the default M1.2 system configuration is valid");

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Planetary City-Builder | M1.2 Orbital System".to_owned(),
            resolution: (1280, 720).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        FrameTimeDiagnosticsPlugin::default(),
        LogDiagnosticsPlugin::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.008, 0.014, 0.035)));

    install_generated_system(app.world_mut(), generated_system)
        .expect("install the generated system into the app world");
    app.add_plugins(SystemScenePlugin).run();
}
