use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};
use planetary_city_builder::{
    presentation::SystemScenePlugin,
    universe::{
        ASTRONOMICAL_UNIT_M, DEFAULT_RING_SYSTEM_PROBABILITY, GenerationConfig, SystemId,
        ValueRange, generate_system, install_generated_system,
    },
};

fn main() {
    let options = match parse_args() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let mut default_generation_config = GenerationConfig::default();
    // This startup fixture showcases dense rings with embedded, crossing, fast-encounter,
    // and retrograde minor-body specimens, while major moons stay beyond dense ring bands.
    default_generation_config.overrides.planet_orbit_radius_m = Some(ValueRange::new(
        0.1 * ASTRONOMICAL_UNIT_M,
        10.0 * ASTRONOMICAL_UNIT_M,
    ));
    default_generation_config.overrides.ring_system_probability =
        Some(DEFAULT_RING_SYSTEM_PROBABILITY);
    // Keep the ordinary gas-giant appearance comparison in the showcase system.
    default_generation_config
        .gas_giant_appearance
        .marbled_style_probability = Some(0.30);
    default_generation_config
        .overrides
        .force_innermost_gas_giant_ring = true;
    default_generation_config
        .minor_moons
        .force_ring_crossing_specimen = true;
    default_generation_config
        .minor_moons
        .force_ring_embedded_specimen = true;
    default_generation_config
        .minor_moons
        .force_ring_fast_encounter_specimen = true;
    default_generation_config
        .minor_moons
        .force_ring_retrograde_specimen = true;
    let generated_system = generate_system(SystemId(1), 1225, &default_generation_config)
        .expect("the default system configuration is valid");

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Planetary City-Builder | M1.3 System Navigation".to_owned(),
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
    let mut scene_plugin = SystemScenePlugin::default();
    if options.debug_inclined_ring_wake {
        scene_plugin = scene_plugin.with_debug_inclined_ring_wake_startup();
    }
    app.add_plugins(scene_plugin);

    #[cfg(feature = "dev-control")]
    if options.control_http {
        planetary_city_builder::presentation::install_http_control(&mut app);
    }

    #[cfg(not(feature = "dev-control"))]
    if options.control_http {
        unreachable!("the argument parser rejects --control-http without dev-control");
    }

    app.run();
}

#[derive(Default)]
struct StartupOptions {
    control_http: bool,
    debug_inclined_ring_wake: bool,
}

fn parse_args() -> Result<StartupOptions, String> {
    let mut options = StartupOptions::default();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--control-http" => options.control_http = true,
            "--debug-inclined-ring-wake" => options.debug_inclined_ring_wake = true,
            _ => return Err(format!("unknown argument: {argument}")),
        }
    }

    #[cfg(not(feature = "dev-control"))]
    if options.control_http {
        return Err(
            "--control-http requires a build with `--features dev-control` (HTTP binds to 127.0.0.1:15702)".to_owned(),
        );
    }

    Ok(options)
}
