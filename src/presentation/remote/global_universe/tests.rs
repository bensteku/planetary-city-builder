use super::*;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use crate::universe::{GenerationConfig, GlobalUniverseSettings, generate_global_universe};

fn test_universe() -> GlobalUniverse {
    let settings = GlobalUniverseSettings::new(
        2,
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
