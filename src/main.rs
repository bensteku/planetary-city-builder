use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    prelude::*,
};
use planetary_city_builder::{
    presentation::{
        NameListCatalogResource, StarfieldPresentationSettings, StarfieldViewConfig,
        SystemScenePlugin,
    },
    starfield::{
        STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
        StarfieldGenerationSettings, StarfieldPositionM, StarfieldRotation, generate_starfield,
    },
    universe::{
        ASTRONOMICAL_UNIT_M, CountRange, DEFAULT_GLOBAL_SYSTEM_COUNT,
        DEFAULT_RING_SYSTEM_PROBABILITY, GenerationConfig, GlobalSystemRecord, GlobalUniverse,
        GlobalUniverseSettings, MAX_GLOBAL_SYSTEM_COUNT, NameListCatalog, PlayableRegionPlacement,
        StarLikeObjectFixture, SystemId, SystemLocalization, ValueRange,
        generate_global_system_record_with_name_catalog, generate_system_with_name_catalog,
        install_global_system,
    },
};

const STARTUP_SYSTEM_SEED: u64 = 1225;
const STARTUP_BLACK_HOLE_CATALOG_INDEX: u32 = 1;
// Seed 453 gives a 4.50 AU S-type binary for close companion viewing.
const BINARY_EVALUATION_SEED: u64 = 453;
const STARTUP_STARFIELD_SEED_DOMAIN: u64 = 0x5354_4152_4649_454c;
/// Physical meters per parsec, used to express provisional generation distances in starfield meters.
const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;
/// Settled-zone radius around Sol, in parsecs.
const SETTLED_SYSTEMS_RADIUS_PC: f64 = 10.0;
/// Provisional bounded gameplay-region radius, in parsecs.
const PLAYABLE_REGION_RADIUS_PC: f64 = 10.0;
/// Maximum overlap between the playable sphere and settled-zone sphere, in parsecs.
const MAXIMUM_SETTLED_BOUNDARY_OVERLAP_PC: f64 = 0.5;

// Prototype-only global-generation inputs. These are tuning starting points, not world limits.
const PROVISIONAL_STARFIELD_GENERATION_SETTINGS: StarfieldGenerationSettings =
    StarfieldGenerationSettings {
        bounds: SphericalStarfieldBounds {
            playable_radius_m: PLAYABLE_REGION_RADIUS_PC * METERS_PER_PARSEC,
            background_gap_m: 5.0 * METERS_PER_PARSEC,
        },
        source_count: 148_000,
        population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
        origin_distance_from_sol_m: StarfieldDistanceRangeM::new(
            (SETTLED_SYSTEMS_RADIUS_PC + PLAYABLE_REGION_RADIUS_PC
                - MAXIMUM_SETTLED_BOUNDARY_OVERLAP_PC)
                * METERS_PER_PARSEC,
            (SETTLED_SYSTEMS_RADIUS_PC + PLAYABLE_REGION_RADIUS_PC) * METERS_PER_PARSEC,
        ),
        background_distance_from_origin_m: StarfieldDistanceRangeM::new(
            15.0 * METERS_PER_PARSEC,
            100_000.0 * METERS_PER_PARSEC,
        ),
    };

const PROVISIONAL_STARFIELD_PRESENTATION_SETTINGS: StarfieldPresentationSettings =
    StarfieldPresentationSettings {
        reference_magnitude_g: 10.0,
        intensity_at_reference: 20.0,
        maximum_intensity: 800.0,
        minimum_visible_intensity: 0.01,
        milky_way_intensity_scale: 0.1,
        exposure_reference_pressure: 8192.0,
        exposure_adaptation_seconds: 0.65,
        exposure_minimum_gain: 0.002,
        point_diameter_px: 1.0,
        maximum_candidates_examined: 148_000,
        maximum_rendered_cues: 124_000,
    };

fn main() {
    let options = match parse_args() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let generation_config = generation_config(options.evaluation_system);
    let seed = match options.evaluation_system {
        Some(EvaluationSystem::Binary) => BINARY_EVALUATION_SEED,
        _ => STARTUP_SYSTEM_SEED,
    };
    let name_catalog_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("namelists");
    let name_catalog = NameListCatalog::load_from_dir(name_catalog_path)
        .expect("the local name-list catalog must be valid");
    let active_system =
        generate_system_with_name_catalog(SystemId(1), seed, &generation_config, &name_catalog)
            .expect("the default system configuration is valid");
    let generated_starfield = generate_starfield(
        seed ^ STARTUP_STARFIELD_SEED_DOMAIN,
        PROVISIONAL_STARFIELD_GENERATION_SETTINGS,
    )
    .expect("the provisional starfield generation settings are valid");
    let active_localization =
        SystemLocalization::new(StarfieldPositionM::ORIGIN, StarfieldRotation::IDENTITY)
            .expect("the initial system localization is valid");
    // The active startup record keeps the showcase profile. The first generated slot uses an
    // accreting black-hole fixture; all other slots and future rebuilds use ordinary settings.
    let global_settings = GlobalUniverseSettings::new(
        DEFAULT_GLOBAL_SYSTEM_COUNT,
        MAX_GLOBAL_SYSTEM_COUNT,
        GenerationConfig::default(),
        PROVISIONAL_STARFIELD_GENERATION_SETTINGS,
    )
    .expect("the initial global universe settings are valid");
    let black_hole_settings = GlobalUniverseSettings::new(
        global_settings.system_count(),
        global_settings.maximum_system_count(),
        GenerationConfig {
            star_like_object_fixture: Some(StarLikeObjectFixture::AccretingBlackHole),
            ..GenerationConfig::default()
        },
        global_settings.starfield_generation(),
    )
    .expect("the startup black-hole showcase settings are valid");
    let playable_region =
        PlayableRegionPlacement::new(generated_starfield.origin_placement.sol_to_origin_m)
            .expect("the generated playable region placement is valid");
    let active_record = GlobalSystemRecord::new(active_system, active_localization)
        .expect("the active system record is valid");
    let mut startup_systems = Vec::with_capacity(DEFAULT_GLOBAL_SYSTEM_COUNT as usize);
    startup_systems.push(active_record);
    for catalog_index in 1..global_settings.system_count() {
        let record_settings = if catalog_index == STARTUP_BLACK_HOLE_CATALOG_INDEX {
            black_hole_settings
        } else {
            global_settings
        };
        startup_systems.push(
            generate_global_system_record_with_name_catalog(
                seed,
                catalog_index,
                record_settings,
                &name_catalog,
            )
            .expect("the default development population is valid for the startup seed"),
        );
    }
    let global_universe = GlobalUniverse::new(
        seed,
        global_settings,
        startup_systems,
        generated_starfield.clone(),
        playable_region,
    )
    .expect("the initial global universe is valid");
    let active_system_id = SystemId(1);
    let starfield_view_input = global_universe
        .system(active_system_id)
        .expect("the selected system exists in the global universe")
        .localization()
        .starfield_view_input();
    let starfield_view = StarfieldViewConfig::new(
        generated_starfield,
        starfield_view_input,
        PROVISIONAL_STARFIELD_PRESENTATION_SETTINGS,
    )
    .expect("the generated starfield and selected-system view are valid");

    run_game(
        global_universe,
        active_system_id,
        starfield_view,
        NameListCatalogResource::new(name_catalog),
        options,
    );
}

fn run_game(
    global_universe: GlobalUniverse,
    active_system_id: SystemId,
    starfield_view: StarfieldViewConfig,
    name_catalog: NameListCatalogResource,
    options: StartupOptions,
) {
    let window_title = match options.evaluation_system {
        Some(EvaluationSystem::Binary) => "Planetary City-Builder | M2 | Binary Evaluation",
        Some(EvaluationSystem::Ternary) => "Planetary City-Builder | M2 | Ternary Evaluation",
        None => "Planetary City-Builder | M2",
    };

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: window_title.to_owned(),
            resolution: (1280, 720).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        FrameTimeDiagnosticsPlugin::default(),
        LogDiagnosticsPlugin::default(),
    ))
    .insert_resource(ClearColor(Color::srgb(0.008, 0.014, 0.035)))
    .insert_resource(global_universe)
    .insert_resource(name_catalog);

    install_global_system(app.world_mut(), active_system_id)
        .expect("install the selected global system into the app world");
    let mut scene_plugin = SystemScenePlugin::default().with_starfield_view(starfield_view);
    if options.debug_ring_plane_moon {
        scene_plugin = scene_plugin.with_debug_ring_plane_moon_startup();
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

#[derive(Clone, Copy)]
enum EvaluationSystem {
    Binary,
    Ternary,
}

impl EvaluationSystem {
    fn star_count(self) -> u8 {
        match self {
            Self::Binary => 2,
            Self::Ternary => 3,
        }
    }
}

#[derive(Default)]
struct StartupOptions {
    control_http: bool,
    debug_ring_plane_moon: bool,
    evaluation_system: Option<EvaluationSystem>,
}

fn generation_config(evaluation_system: Option<EvaluationSystem>) -> GenerationConfig {
    if let Some(evaluation_system) = evaluation_system {
        let mut config = GenerationConfig::default();
        config.overrides.star_count = Some(CountRange::new(
            evaluation_system.star_count(),
            evaluation_system.star_count(),
        ));
        return config;
    }

    // Keep the approved showcase planets and a deterministic solar-type primary.
    let mut config = GenerationConfig::solar_like();
    config.overrides.star_count = Some(CountRange::new(1, 1));
    config.overrides.planet_orbit_radius_m = Some(ValueRange::new(
        0.1 * ASTRONOMICAL_UNIT_M,
        10.0 * ASTRONOMICAL_UNIT_M,
    ));
    config.overrides.ring_system_probability = Some(DEFAULT_RING_SYSTEM_PROBABILITY);
    config.gas_giant_appearance.marbled_style_probability = Some(0.30);
    config.overrides.force_innermost_gas_giant_ring = true;
    config
}

fn parse_args() -> Result<StartupOptions, String> {
    let mut options = StartupOptions::default();
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--control-http" => options.control_http = true,
            "--debug-ring-plane-moon" => options.debug_ring_plane_moon = true,
            "--evaluation-system" => {
                if options.evaluation_system.is_some() {
                    return Err("--evaluation-system may be specified only once".to_owned());
                }
                let value = arguments
                    .next()
                    .ok_or("--evaluation-system requires binary or ternary")?;
                options.evaluation_system = Some(match value.as_str() {
                    "binary" => EvaluationSystem::Binary,
                    "ternary" => EvaluationSystem::Ternary,
                    _ => return Err("--evaluation-system must be binary or ternary".to_owned()),
                });
            }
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
