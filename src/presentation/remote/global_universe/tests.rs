use super::*;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use crate::universe::{
    DEFAULT_GLOBAL_SYSTEM_COUNT, GenerationConfig, GlobalUniverseSettings,
    MAX_GLOBAL_GENERATION_WORK_UNITS, MAX_GLOBAL_RETAINED_RECORD_BYTES, MAX_GLOBAL_SYSTEM_COUNT,
    generate_global_universe,
};

fn test_universe() -> GlobalUniverse {
    test_universe_with_count(2)
}

fn test_universe_with_count(system_count: u32) -> GlobalUniverse {
    let settings = GlobalUniverseSettings::new(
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
    .expect("test settings are valid");
    generate_global_universe(731, settings).expect("test global universe is valid")
}

#[test]
fn query_returns_stable_catalog_ids_and_explicit_global_and_local_data() {
    let universe = test_universe();
    let active = universe.systems().next().expect("catalog is nonempty");
    let active_id = active.id().0;
    let metadata = GeneratedSystemMetadata {
        id: active.id(),
        name: active.system().name.clone(),
        seed: active.system().seed,
        generator_version: active.system().generator_version,
        config: active.system().config.clone(),
        resolved_config: active.system().resolved_config.clone(),
        frame_ids: active
            .system()
            .frames
            .iter()
            .map(|frame| frame.id)
            .collect(),
    };
    let mut world = World::new();
    world.insert_resource(universe);
    world.insert_resource(metadata);

    let response = inspect_global_universe(
        In(Some(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "catalog_start": 0,
            "catalog_count": 1
        }))),
        &mut world,
    )
    .expect("query result is JSON-safe");

    assert_eq!(response["schema_version"], ACTION_SCHEMA_VERSION);
    assert_eq!(response["world_seed"], 731);
    assert_eq!(
        response["limits"]["default_system_count"],
        DEFAULT_GLOBAL_SYSTEM_COUNT
    );
    assert_eq!(
        response["limits"]["hard_maximum_system_count"],
        MAX_GLOBAL_SYSTEM_COUNT
    );
    assert_eq!(
        response["limits"]["estimated_retained_record_bytes"],
        MAX_GLOBAL_RETAINED_RECORD_BYTES
    );
    assert_eq!(
        response["limits"]["deterministic_work_units"],
        MAX_GLOBAL_GENERATION_WORK_UNITS
    );
    assert!(
        response["resource_estimate"]["estimated_retained_record_bytes"]
            .as_u64()
            .is_some_and(|estimate| estimate <= MAX_GLOBAL_RETAINED_RECORD_BYTES)
    );
    assert!(
        response["resource_estimate"]["deterministic_work_units"]
            .as_u64()
            .is_some_and(|estimate| estimate <= MAX_GLOBAL_GENERATION_WORK_UNITS)
    );
    assert_eq!(response["active_system_id"], active_id);
    assert_eq!(response["catalog"]["systems"][0]["system_id"], active_id);
    assert!(
        response["catalog"]["systems"][0]["localization"]["position_m"][0]
            .as_f64()
            .is_some()
    );
    assert!(
        response["catalog"]["systems"][0]["system_local"]["body_ids"]
            .as_array()
            .is_some_and(|ids| !ids.is_empty())
    );
}

#[test]
fn query_rejects_unbounded_or_out_of_range_pages() {
    let mut world = World::new();
    world.insert_resource(test_universe());

    for request in [
        json!({"schema_version": ACTION_SCHEMA_VERSION, "catalog_count": 0}),
        json!({"schema_version": ACTION_SCHEMA_VERSION, "catalog_count": 129}),
        json!({"schema_version": ACTION_SCHEMA_VERSION, "catalog_start": 3}),
    ] {
        let response = inspect_global_universe(In(Some(request)), &mut world)
            .expect("rejection result is JSON-safe");
        assert_eq!(response["status"], "rejected");
    }
}

#[test]
fn query_returns_consecutive_bounded_pages_in_stable_id_order() {
    let universe = test_universe_with_count(3);
    let expected_ids = universe
        .systems()
        .map(|record| record.id().0)
        .collect::<Vec<_>>();
    let mut world = World::new();
    world.insert_resource(universe);

    let first_page = inspect_global_universe(
        In(Some(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "catalog_start": 0,
            "catalog_count": 2
        }))),
        &mut world,
    )
    .expect("first catalog page is JSON-safe");
    let second_page = inspect_global_universe(
        In(Some(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "catalog_start": 2,
            "catalog_count": 2
        }))),
        &mut world,
    )
    .expect("second catalog page is JSON-safe");
    let end_page = inspect_global_universe(
        In(Some(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "catalog_start": 3,
            "catalog_count": 1
        }))),
        &mut world,
    )
    .expect("page starting at catalog end is JSON-safe");
    let first_ids = first_page["catalog"]["systems"]
        .as_array()
        .expect("first page has a systems array")
        .iter()
        .map(|system| system["system_id"].as_u64().expect("stable ID is unsigned"))
        .collect::<Vec<_>>();
    let second_ids = second_page["catalog"]["systems"]
        .as_array()
        .expect("second page has a systems array")
        .iter()
        .map(|system| system["system_id"].as_u64().expect("stable ID is unsigned"))
        .collect::<Vec<_>>();

    assert_eq!(first_page["catalog"]["total_system_count"], 3);
    assert_eq!(second_page["catalog"]["total_system_count"], 3);
    assert_eq!(first_ids, expected_ids[..2]);
    assert_eq!(second_ids, expected_ids[2..]);
    assert!(
        end_page["catalog"]["systems"]
            .as_array()
            .is_some_and(|systems| systems.is_empty())
    );
}
