use super::build_global_universe_replacement;
use crate::presentation::StarfieldPresentationSettings;
use crate::presentation::scene::StarfieldViewConfig;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use crate::universe::{
    GenerationConfig, GlobalUniverse, GlobalUniverseSettings, SystemId, generate_global_universe,
};

fn settings(system_count: u32) -> GlobalUniverseSettings {
    GlobalUniverseSettings::new(
        system_count,
        4,
        GenerationConfig::default(),
        StarfieldGenerationSettings {
            bounds: SphericalStarfieldBounds {
                playable_radius_m: 1.0e6,
                background_gap_m: 100.0,
            },
            source_count: 0,
            population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
            origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
            background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
        },
    )
    .expect("test settings are valid")
}

fn starfield_view(universe: &GlobalUniverse, system_id: SystemId) -> StarfieldViewConfig {
    let record = universe.system(system_id).expect("test system exists");
    StarfieldViewConfig::new(
        universe.starfield().clone(),
        record.localization().starfield_view_input(),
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
            maximum_candidates_examined: 128,
            maximum_rendered_cues: 128,
        },
    )
    .expect("test starfield view is valid")
}

#[test]
fn reconstruction_reuses_settings_and_preserves_a_catalog_system_id() {
    let settings = settings(2);
    let current = generate_global_universe(731, settings).expect("current universe is valid");
    let current_id = current.systems().next().expect("catalog is nonempty").id();
    let current_view = starfield_view(&current, current_id);

    let (rebuilt, active_system, _) =
        build_global_universe_replacement(731, settings, current_id, Some(&current_view), None)
            .expect("global universe reconstruction succeeds");

    assert_eq!(rebuilt, current);
    assert_eq!(rebuilt.settings(), settings);
    assert_eq!(active_system.id, current_id);
}

#[test]
fn reconstruction_uses_first_stable_catalog_id_when_current_id_is_absent() {
    let reconstruction_settings = settings(2);
    let current =
        generate_global_universe(731, reconstruction_settings).expect("current universe is valid");
    let current_view = starfield_view(
        &current,
        current.systems().next().expect("catalog is nonempty").id(),
    );

    let (rebuilt, active_system, _) = build_global_universe_replacement(
        732,
        reconstruction_settings,
        SystemId(0),
        Some(&current_view),
        None,
    )
    .expect("global universe reconstruction succeeds");

    assert_eq!(
        active_system.id,
        rebuilt.systems().next().expect("catalog is nonempty").id()
    );
}

#[test]
fn reconstruction_uses_settings_supplied_by_the_action() {
    let current = generate_global_universe(731, settings(2)).expect("current universe is valid");
    let current_id = current.systems().next().expect("catalog is nonempty").id();
    let current_view = starfield_view(&current, current_id);
    let requested_settings = settings(3);

    let (rebuilt, _, _) = build_global_universe_replacement(
        732,
        requested_settings,
        current_id,
        Some(&current_view),
        None,
    )
    .expect("global universe reconstruction succeeds");

    assert_eq!(rebuilt.settings(), requested_settings);
    assert_eq!(rebuilt.system_count(), 3);
}

#[test]
fn failed_global_rebuild_preparation_leaves_installed_universe_and_view_unchanged() {
    let installed = generate_global_universe(731, settings(2)).expect("current universe is valid");
    let installed_world_seed = installed.world_seed();
    let installed_settings = installed.settings();
    let installed_starfield = installed.starfield().clone();
    let installed_placement = installed.playable_region_placement();
    let installed_records = installed
        .systems()
        .map(|record| (record.id(), record.system().clone(), record.localization()))
        .collect::<Vec<_>>();
    let current_id = installed
        .systems()
        .next()
        .expect("catalog is nonempty")
        .id();
    let current_view = starfield_view(&installed, current_id);
    let current_view_settings = current_view.presentation_settings();
    let mut failing_generation = GenerationConfig::default();
    failing_generation.overrides.gas_giant_probability = Some(0.0);
    failing_generation.overrides.force_innermost_gas_giant_ring = true;
    let failing_settings = GlobalUniverseSettings::new(
        3,
        4,
        failing_generation,
        installed.settings().starfield_generation(),
    )
    .expect("settings pass validation and fail at deterministic system generation");

    let result = build_global_universe_replacement(
        2_222,
        failing_settings,
        current_id,
        Some(&current_view),
        None,
    );

    assert!(matches!(result, Err(error) if error.contains("catalog slot 0")));
    assert_eq!(installed.world_seed(), installed_world_seed);
    assert_eq!(installed.settings(), installed_settings);
    assert_eq!(installed.starfield(), &installed_starfield);
    assert_eq!(installed.playable_region_placement(), installed_placement);
    assert_eq!(
        installed
            .systems()
            .map(|record| (record.id(), record.system().clone(), record.localization()))
            .collect::<Vec<_>>(),
        installed_records
    );
    assert_eq!(current_view.presentation_settings(), current_view_settings);
}
