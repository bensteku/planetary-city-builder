use super::*;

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
fn summary_is_stable_and_matches_the_golden_fixture() {
    let actual = format_system_summary(&generated(42));
    let expected = include_str!("../fixtures/system_seed_42.txt").replace("\r\n", "\n");
    assert_eq!(actual, expected);
}
