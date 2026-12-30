use super::super::GLOBAL_UNIVERSE_GENERATOR_VERSION;
use super::*;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldFixtureId, StarfieldGenerationSettings,
};
use crate::universe::{GenerationConfig, GenerationError};

fn settings(system_count: u32, system_generation: GenerationConfig) -> GlobalUniverseSettings {
    GlobalUniverseSettings::new(
        system_count,
        4,
        system_generation,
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
    .expect("catalog settings are valid")
}

#[test]
fn same_seed_and_settings_reproduce_catalog_records() {
    let settings = settings(3, GenerationConfig::default());
    let first = generate_global_system_catalog(824, settings).expect("first catalog");
    let second = generate_global_system_catalog(824, settings).expect("second catalog");

    assert_eq!(first, second);
    assert_eq!(first.len(), 3);
    assert_eq!(
        first.iter().map(GlobalSystemRecord::id).collect::<Vec<_>>(),
        second
            .iter()
            .map(GlobalSystemRecord::id)
            .collect::<Vec<_>>()
    );
    let unique_ids = first
        .iter()
        .map(GlobalSystemRecord::id)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(unique_ids.len(), first.len());
}

#[test]
fn named_world_seed_matrix_reconstructs_exact_catalogs() {
    const WORLD_SEEDS: [u64; 3] = [731, 824, 2_222];
    const REQUESTED_SYSTEM_COUNT: u32 = 3;
    let settings = settings(REQUESTED_SYSTEM_COUNT, GenerationConfig::default());

    for world_seed in WORLD_SEEDS {
        let first = generate_global_system_catalog(world_seed, settings)
            .expect("first catalog for named world seed");
        let reconstructed = generate_global_system_catalog(world_seed, settings)
            .expect("reconstructed catalog for named world seed");
        let unique_ids = first
            .iter()
            .map(GlobalSystemRecord::id)
            .collect::<std::collections::BTreeSet<_>>();

        assert_eq!(first, reconstructed, "world seed {world_seed}");
        assert_eq!(first.len(), REQUESTED_SYSTEM_COUNT as usize);
        assert_eq!(unique_ids.len(), REQUESTED_SYSTEM_COUNT as usize);
    }
}

#[test]
fn catalog_index_keeps_system_id_and_outputs_stable_when_count_grows_or_order_changes() {
    let two_systems = settings(2, GenerationConfig::default());
    let three_systems = settings(3, GenerationConfig::default());
    let first = generate_global_system_catalog(255, two_systems).expect("two-system catalog");
    let extended = generate_global_system_catalog(255, three_systems).expect("extended catalog");
    let reverse_second =
        generate_global_system_record(255, 1, three_systems).expect("system at catalog index one");
    let reverse_first =
        generate_global_system_record(255, 0, three_systems).expect("system at catalog index zero");

    assert_eq!(first, extended[..2]);
    assert_eq!(reverse_first, extended[0]);
    assert_eq!(reverse_second, extended[1]);
}

#[test]
fn system_content_and_global_placement_use_independent_seed_domains() {
    let ordinary = generate_global_system_record(441, 0, settings(1, GenerationConfig::default()))
        .expect("ordinary generated system");
    let solar_like =
        generate_global_system_record(441, 0, settings(1, GenerationConfig::solar_like()))
            .expect("solar-like generated system");

    assert_eq!(ordinary.id(), solar_like.id());
    assert_eq!(ordinary.localization(), solar_like.localization());
    assert_ne!(ordinary.system().config, solar_like.system().config);
}

#[test]
fn generated_positions_stay_inside_the_playable_sphere_and_rotations_are_normalized() {
    let settings = settings(4, GenerationConfig::default());
    let catalog = generate_global_system_catalog(912, settings).expect("generated catalog");
    let bounds = settings.starfield_generation().bounds;

    assert!(catalog.iter().all(|record| {
        let localization = record.localization();
        bounds.contains_playable_position(localization.position_m())
            && localization
                .system_to_starfield_rotation()
                .validate()
                .is_ok()
    }));
}

#[test]
fn full_generation_reproduces_world_data_and_shares_the_virtual_anchor() {
    let settings = settings(2, GenerationConfig::default());
    let first = generate_global_universe(178, settings).expect("first global universe");
    let second = generate_global_universe(178, settings).expect("second global universe");

    assert_eq!(first, second);
    assert_eq!(first.generator_version(), GLOBAL_UNIVERSE_GENERATOR_VERSION);
    assert_eq!(first.system_count(), 2);
    assert_eq!(
        first.playable_region_placement().earth_to_center_m(),
        first.starfield().origin_placement.sol_to_origin_m
    );
    assert!(
        first
            .starfield()
            .fixtures
            .iter()
            .any(|fixture| fixture.id == StarfieldFixtureId::Sol)
    );
}

#[test]
fn starfield_population_size_does_not_perturb_system_catalog_or_world_placement() {
    let no_background_sources = settings(2, GenerationConfig::default());
    let one_background_source = GlobalUniverseSettings::new(
        2,
        4,
        GenerationConfig::default(),
        StarfieldGenerationSettings {
            source_count: 1,
            ..no_background_sources.starfield_generation()
        },
    )
    .expect("one-source starfield settings are valid");
    let first = generate_global_universe(299, no_background_sources)
        .expect("universe without generated background sources");
    let second = generate_global_universe(299, one_background_source)
        .expect("universe with one generated background source");

    assert_eq!(
        first.systems().collect::<Vec<_>>(),
        second.systems().collect::<Vec<_>>()
    );
    assert_eq!(
        first.playable_region_placement(),
        second.playable_region_placement()
    );
    assert_ne!(
        first.starfield().synthetic_stars,
        second.starfield().synthetic_stars
    );
}

#[test]
fn generation_error_identifies_the_failing_catalog_slot_and_is_reproducible() {
    let mut generation = GenerationConfig::default();
    generation.overrides.gas_giant_probability = Some(0.0);
    generation.overrides.force_innermost_gas_giant_ring = true;
    let settings = settings(3, generation);

    let first = generate_global_universe(2_222, settings)
        .expect_err("forced ring cannot be placed when gas giants are disabled");
    let second = generate_global_universe(2_222, settings)
        .expect_err("same unsupported settings must fail again");
    let independently_requested_slot = generate_global_system_record(2_222, 1, settings)
        .expect_err("requested slot also reports its own deterministic failure");

    assert_eq!(first, second);
    let message = first.to_string();
    assert!(message.contains("catalog slot 0"));
    assert!(message.contains("system ID"));
    assert!(matches!(
        first,
        GlobalUniverseGenerationError::CatalogGeneration(
            GlobalCatalogGenerationError::SystemGeneration {
                catalog_index: 0,
                system_id,
                error: GenerationError::MissingForcedRingHost,
            }
        ) if system_id.0 != 0
    ));
    assert!(matches!(
        independently_requested_slot,
        GlobalCatalogGenerationError::SystemGeneration {
            catalog_index: 1,
            system_id,
            error: GenerationError::MissingForcedRingHost,
        } if system_id.0 != 0
    ));
}
