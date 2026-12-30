use super::*;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings, StarfieldOriginPlacement, generate_starfield_at_origin,
};
use crate::universe::evaluate_system_positions_with_frames;

fn starfield_settings(source_count: u32) -> StarfieldGenerationSettings {
    StarfieldGenerationSettings {
        bounds: SphericalStarfieldBounds {
            playable_radius_m: 1.0e6,
            background_gap_m: 100.0,
        },
        source_count,
        population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
        origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
        background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
    }
}

fn system(id: u64) -> super::super::model::GeneratedSystem {
    super::super::generation::generate_system(SystemId(id), id + 100, &GenerationConfig::default())
        .expect("test system generation settings are valid")
}

fn localization(x_m: f64) -> SystemLocalization {
    SystemLocalization::new(
        StarfieldPositionM::new(x_m, 0.0, 0.0),
        StarfieldRotation::IDENTITY,
    )
    .expect("test localization is valid")
}

fn record(id: u64) -> GlobalSystemRecord {
    GlobalSystemRecord::new(system(id), localization(id as f64 * 10_000.0))
        .expect("test system localization is valid")
}

fn generated_starfield(settings: StarfieldGenerationSettings) -> GeneratedStarfield {
    generate_starfield_at_origin(
        900,
        settings,
        StarfieldOriginPlacement {
            sol_to_origin_m: playable_region().earth_to_center_m(),
        },
    )
    .expect("test starfield settings are valid")
}

fn universe_settings(system_count: u32, maximum_system_count: u32) -> GlobalUniverseSettings {
    GlobalUniverseSettings::new(
        system_count,
        maximum_system_count,
        GenerationConfig::default(),
        starfield_settings(0),
    )
    .expect("test universe settings are valid")
}

fn playable_region() -> PlayableRegionPlacement {
    PlayableRegionPlacement::new(StarfieldOffsetM::new(1.0e16, -2.0e15, 0.0))
        .expect("test playable-region placement is valid")
}

#[test]
fn system_localization_requires_finite_position_and_normalized_orientation() {
    assert!(
        SystemLocalization::new(
            StarfieldPositionM::new(1.0e16, 2.0e16, 0.0),
            StarfieldRotation::IDENTITY,
        )
        .is_ok()
    );

    assert_eq!(
        SystemLocalization::new(
            StarfieldPositionM::new(f64::NAN, 0.0, 0.0),
            StarfieldRotation::IDENTITY,
        ),
        Err(SystemLocalizationError::InvalidPosition)
    );
    assert!(matches!(
        SystemLocalization::new(
            StarfieldPositionM::ORIGIN,
            StarfieldRotation {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 2.0,
            },
        ),
        Err(SystemLocalizationError::InvalidOrientation(_))
    ));
}

#[test]
fn localization_view_input_preserves_starfield_position_and_system_orientation() {
    let position_m = StarfieldPositionM::new(1.0e17, -2.0e17, 3.0e17);
    let orientation = StarfieldRotation {
        x: 0.0,
        y: 0.0,
        z: std::f64::consts::FRAC_1_SQRT_2,
        w: std::f64::consts::FRAC_1_SQRT_2,
    };
    let localization =
        SystemLocalization::new(position_m, orientation).expect("valid global localization");

    let view_input = localization.starfield_view_input();
    assert_eq!(view_input.observer_position_m, position_m);
    assert_eq!(view_input.system_to_starfield_rotation, orientation);
}

#[test]
fn playable_region_rejects_nonfinite_or_unrepresentable_meter_offsets() {
    assert_eq!(
        PlayableRegionPlacement::new(StarfieldOffsetM::new(f64::INFINITY, 0.0, 0.0)),
        Err(GlobalUniverseError::InvalidPlayableRegionPlacement)
    );
    assert_eq!(
        PlayableRegionPlacement::new(StarfieldOffsetM::new(f64::MAX, f64::MAX, f64::MAX)),
        Err(GlobalUniverseError::InvalidPlayableRegionPlacement)
    );
}

#[test]
fn global_universe_owns_complete_records_and_indexes_stable_ids() {
    let system_two = system(2);
    let expected_body_count = system_two.bodies.len();
    let expected_frame_count = system_two.frames.len();
    let universe = GlobalUniverse::new(
        1234,
        universe_settings(2, 2),
        vec![
            GlobalSystemRecord::new(system_two, localization(20_000.0)).unwrap(),
            record(1),
        ],
        generated_starfield(starfield_settings(0)),
        playable_region(),
    )
    .expect("the test universe is valid");

    assert_eq!(universe.world_seed(), 1234);
    assert_eq!(universe.system_count(), 2);
    assert_eq!(
        universe.system(SystemId(2)).unwrap().system().bodies.len(),
        expected_body_count
    );
    assert_eq!(
        universe.system(SystemId(2)).unwrap().system().frames.len(),
        expected_frame_count
    );
    assert_eq!(
        universe
            .systems()
            .map(GlobalSystemRecord::id)
            .collect::<Vec<_>>(),
        [SystemId(1), SystemId(2)]
    );
    assert_eq!(
        universe
            .system(SystemId(2))
            .unwrap()
            .localization()
            .starfield_view_input()
            .observer_position_m,
        StarfieldPositionM::new(20_000.0, 0.0, 0.0)
    );
    assert_eq!(
        universe.playable_region_placement().earth_to_center_m(),
        StarfieldOffsetM::new(1.0e16, -2.0e15, 0.0)
    );
}

#[test]
fn global_universe_rejects_duplicate_ids_and_catalog_overflow() {
    let duplicate = GlobalUniverse::new(
        1,
        universe_settings(2, 2),
        vec![record(7), record(7)],
        generated_starfield(starfield_settings(0)),
        playable_region(),
    );
    assert_eq!(
        duplicate,
        Err(GlobalUniverseError::DuplicateSystemId(SystemId(7)))
    );

    let overflow = GlobalUniverse::new(
        1,
        universe_settings(1, 1),
        vec![record(8), record(9)],
        generated_starfield(starfield_settings(0)),
        playable_region(),
    );
    assert_eq!(
        overflow,
        Err(GlobalUniverseError::SystemCountExceedsLimit { count: 2, limit: 1 })
    );
}

#[test]
fn replacing_catalog_system_data_preserves_its_global_localization() {
    let id = SystemId(7);
    let settings = universe_settings(1, 4);
    let original = GlobalSystemRecord::new(system(id.0), localization(12_000.0))
        .expect("original system record is valid");
    let mut universe = GlobalUniverse::new(
        41,
        settings,
        vec![original],
        generated_starfield(settings.starfield_generation()),
        playable_region(),
    )
    .expect("global universe is valid");
    let original_localization = universe
        .system(id)
        .expect("catalog has the system")
        .localization();
    let replacement =
        super::super::generation::generate_system(id, 1_234, &GenerationConfig::default())
            .expect("replacement system is valid");

    universe
        .replace_system_data(replacement.clone())
        .expect("catalog system can be replaced");

    let record = universe.system(id).expect("catalog retains the system");
    assert_eq!(record.system(), &replacement);
    assert_eq!(record.localization(), original_localization);
}

#[test]
fn global_localization_does_not_change_system_local_positions() {
    let generated = super::super::generation::generate_system(
        SystemId(12),
        9_876,
        &GenerationConfig::solar_like(),
    )
    .expect("solar-like system generation settings are valid");
    let origin_record = GlobalSystemRecord::new(
        generated.clone(),
        SystemLocalization::new(StarfieldPositionM::ORIGIN, StarfieldRotation::IDENTITY)
            .expect("origin localization is valid"),
    )
    .expect("origin system record is valid");
    let relocated_record = GlobalSystemRecord::new(
        generated,
        SystemLocalization::new(
            StarfieldPositionM::new(8.0e15, -3.0e15, 2.0e15),
            StarfieldRotation {
                x: 0.0,
                y: 0.0,
                z: std::f64::consts::FRAC_1_SQRT_2,
                w: std::f64::consts::FRAC_1_SQRT_2,
            },
        )
        .expect("relocated localization is valid"),
    )
    .expect("relocated system record is valid");

    let evaluate = |record: &GlobalSystemRecord| {
        let mut bodies = Vec::new();
        let mut frames = Vec::new();
        evaluate_system_positions_with_frames(
            &record.system().bodies,
            &record.system().frames,
            1_234.5,
            &mut bodies,
            &mut frames,
        )
        .expect("system-local positions evaluate");
        (bodies, frames)
    };

    assert_ne!(
        origin_record.localization(),
        relocated_record.localization()
    );
    assert_eq!(origin_record.system(), relocated_record.system());
    let origin_positions = evaluate(&origin_record);
    let relocated_positions = evaluate(&relocated_record);
    assert_eq!(origin_positions, relocated_positions);
    assert!(
        origin_positions
            .0
            .iter()
            .any(|position| position.system_position_m != crate::universe::OrbitalPosition::ZERO)
    );
}

#[test]
fn global_universe_rejects_systems_outside_the_playable_sphere() {
    let outside = GlobalSystemRecord::new(system(10), localization(1.0e6 + 1.0))
        .expect("finite localization can be checked against world bounds");
    let result = GlobalUniverse::new(
        1,
        universe_settings(1, 1),
        vec![outside],
        generated_starfield(starfield_settings(0)),
        playable_region(),
    );

    assert_eq!(
        result,
        Err(GlobalUniverseError::SystemOutsidePlayableBounds(SystemId(
            10
        )))
    );
}

#[test]
fn global_universe_requires_starfield_data_to_match_its_generation_settings() {
    let result = GlobalUniverse::new(
        1,
        universe_settings(1, 1),
        vec![record(1)],
        generated_starfield(starfield_settings(1)),
        playable_region(),
    );

    assert_eq!(result, Err(GlobalUniverseError::StarfieldSettingsMismatch));
}

#[test]
fn global_universe_requires_the_starfield_and_playable_region_to_share_the_virtual_anchor() {
    let result = GlobalUniverse::new(
        1,
        universe_settings(1, 1),
        vec![record(1)],
        generated_starfield(starfield_settings(0)),
        PlayableRegionPlacement::new(StarfieldOffsetM::new(0.0, 1.5e16, 0.0)).unwrap(),
    );

    assert_eq!(
        result,
        Err(GlobalUniverseError::PlayableRegionPlacementMismatch)
    );
}

#[test]
fn settings_reject_zero_catalog_limit() {
    assert_eq!(
        GlobalUniverseSettings::new(1, 0, GenerationConfig::default(), starfield_settings(0),),
        Err(GlobalUniverseError::EmptyCatalogLimit)
    );
}

#[test]
fn settings_accept_catalog_limit_at_application_maximum() {
    let settings = GlobalUniverseSettings::new(
        1,
        MAX_GLOBAL_SYSTEM_COUNT,
        GenerationConfig::default(),
        starfield_settings(0),
    )
    .expect("application maximum is inclusive");

    assert_eq!(settings.maximum_system_count(), MAX_GLOBAL_SYSTEM_COUNT);
}

#[test]
fn default_development_population_is_32_and_can_grow_to_the_hard_ceiling() {
    assert_eq!(DEFAULT_GLOBAL_SYSTEM_COUNT, 32);
    let settings = GlobalUniverseSettings::new(
        DEFAULT_GLOBAL_SYSTEM_COUNT,
        MAX_GLOBAL_SYSTEM_COUNT,
        GenerationConfig::default(),
        starfield_settings(0),
    )
    .expect("default development population settings are valid");

    assert_eq!(settings.system_count(), 32);
    assert_eq!(settings.maximum_system_count(), MAX_GLOBAL_SYSTEM_COUNT);
}

#[test]
fn settings_reject_catalog_limit_above_application_maximum() {
    let requested_limit = MAX_GLOBAL_SYSTEM_COUNT + 1;

    assert_eq!(
        GlobalUniverseSettings::new(
            1,
            requested_limit,
            GenerationConfig::default(),
            starfield_settings(0),
        ),
        Err(GlobalUniverseError::CatalogLimitExceedsAbsoluteMaximum {
            limit: requested_limit,
            maximum: MAX_GLOBAL_SYSTEM_COUNT,
        })
    );
}

#[test]
fn settings_reject_catalog_counts_above_the_configured_limit() {
    assert_eq!(
        GlobalUniverseSettings::new(3, 2, GenerationConfig::default(), starfield_settings(0),),
        Err(GlobalUniverseError::SystemCountExceedsLimit { count: 3, limit: 2 })
    );
}

#[test]
fn settings_store_normalized_system_generation_inputs() {
    let standard =
        GlobalUniverseSettings::new(1, 4, GenerationConfig::default(), starfield_settings(0))
            .expect("standard settings are valid");
    let mut rescaled_profile_weights = GenerationConfig::default();
    rescaled_profile_weights.profile_weights.solar_like = 7.0;
    let equivalent =
        GlobalUniverseSettings::new(1, 4, rescaled_profile_weights, starfield_settings(0))
            .expect("equivalent profile weights are valid");

    assert_eq!(standard, equivalent);
}
