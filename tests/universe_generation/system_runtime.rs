use super::*;
use planetary_city_builder::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use planetary_city_builder::universe::{
    GlobalUniverse, GlobalUniverseSettings, OrbitalFrameRecord, generate_global_universe,
    install_global_system,
};

#[test]
fn ecs_install_keeps_domain_ids_separate_from_runtime_entities() {
    let system = generated(42);
    let expected: Vec<_> = system.bodies.iter().map(|body| body.id).collect();
    let mut world = World::new();
    let entities = install_generated_system(&mut world, system.clone()).expect("install system");

    assert_eq!(
        entities.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(world.resource::<GeneratedSystemMetadata>().seed, 42);
    assert_eq!(
        world.resource::<HabitabilityScreenRuntime>().screen(),
        &system.habitability_screen
    );
    for (body_id, entity) in entities {
        assert_eq!(world.get::<BodyRecord>(entity).unwrap().id, body_id);
    }

    assert_eq!(
        install_generated_system(&mut world, system),
        Err(InstallError::WorldAlreadyHasSystem {
            existing: SystemId(1),
            requested: SystemId(1),
        })
    );
}

#[test]
fn global_system_install_can_be_rebuilt_without_changing_the_catalog_record() {
    let settings = GlobalUniverseSettings::new(
        2,
        2,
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
    .expect("global universe settings");
    let universe = generate_global_universe(824, settings).expect("global universe");
    let selected_id = universe.systems().nth(1).expect("second system").id();
    let expected_system = universe
        .system(selected_id)
        .expect("selected system")
        .system()
        .clone();
    let expected_localization = universe
        .system(selected_id)
        .expect("selected system")
        .localization();
    let mut world = World::new();
    world.insert_resource(universe);

    let first_entities = install_global_system(&mut world, selected_id).expect("first install");
    assert_eq!(
        first_entities.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        expected_system
            .bodies
            .iter()
            .map(|body| body.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(world.resource::<GeneratedSystemMetadata>().id, selected_id);
    assert_eq!(
        world.resource::<GeneratedSystemMetadata>().seed,
        expected_system.seed
    );
    assert_eq!(
        world.resource::<HabitabilityScreenRuntime>().screen(),
        &expected_system.habitability_screen
    );
    let first_frame_ids = installed_frame_ids(&mut world);
    assert_eq!(
        first_frame_ids,
        expected_system
            .frames
            .iter()
            .map(|frame| frame.id)
            .collect::<Vec<_>>()
    );

    let catalog = world
        .remove_resource::<GlobalUniverse>()
        .expect("global catalog remains in world state");
    drop(world);
    let mut world = World::new();
    world.insert_resource(catalog);

    let second_entities = install_global_system(&mut world, selected_id).expect("reinstall");
    assert_eq!(
        second_entities
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        first_entities.iter().map(|(id, _)| *id).collect::<Vec<_>>()
    );
    assert_eq!(installed_frame_ids(&mut world), first_frame_ids);
    let record = world
        .resource::<GlobalUniverse>()
        .system(selected_id)
        .expect("catalog record survives scene rebuild");
    assert_eq!(record.system(), &expected_system);
    assert_eq!(record.localization(), expected_localization);
}

fn installed_frame_ids(world: &mut World) -> Vec<planetary_city_builder::universe::OrbitalFrameId> {
    let mut query = world.query::<&OrbitalFrameRecord>();
    query.iter(world).map(|frame| frame.id).collect()
}

#[test]
fn summary_is_stable_and_matches_the_golden_fixture() {
    let actual = format_system_summary(&generated(42));
    let expected = include_str!("../fixtures/system_seed_42.txt").replace("\r\n", "\n");
    assert_eq!(actual, expected);
}
