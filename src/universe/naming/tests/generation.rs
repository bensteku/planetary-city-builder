use std::collections::{BTreeSet, HashSet};

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::universe::{
    CountRange, GenerationConfig, NameDrawPolicy, NameListCatalog, NameTarget, SystemId,
    generate_system_with_name_catalog,
};

use super::super::assignment::{assign_generated_names, choose_name, naming_rng, weighted_index};

fn catalog(scope: &str, list_weight: f64, entry_weights: &[f64]) -> NameListCatalog {
    let entries = entry_weights
        .iter()
        .enumerate()
        .map(|(index, weight)| {
            format!(r#"{{"id":"name-{index}","name":"Name {index}","weight":{weight}}}"#)
        })
        .collect::<Vec<_>>()
        .join(",");
    let document = format!(
        r#"{{
          "schema_version":1,
          "condition_language":"cel",
          "id":"test-names",
          "title":"Test Names",
          "applies_to":{{"object_kinds":["{scope}"]}},
          "list_weight":{list_weight},
          "sections":[{{"entries":[{entries}]}}]
        }}"#
    );
    NameListCatalog::from_json_documents([("generation-test.json".to_owned(), document)])
        .expect("test catalog is valid")
}

#[test]
fn ineligible_system_targets_keep_their_id_name() {
    let catalog = catalog("body", 1.0, &[1.0]);
    let mut first = "system-73".to_owned();
    let mut no_bodies = [];

    assign_generated_names(
        SystemId(73),
        911,
        &mut first,
        &mut no_bodies,
        &catalog,
        NameDrawPolicy::Unique,
    )
    .expect("system target has no matching list");

    assert_eq!(first, "system-73");
}

#[test]
fn eligible_system_name_is_reproducible_for_the_same_seed() {
    let catalog = catalog("system", 1.0, &[1.0, 1.0]);
    let mut first = "system-73".to_owned();
    let mut repeated = first.clone();
    let mut no_bodies = [];

    for system_name in [&mut first, &mut repeated] {
        assign_generated_names(
            SystemId(73),
            911,
            system_name,
            &mut no_bodies,
            &catalog,
            NameDrawPolicy::Unique,
        )
        .expect("system target has eligible names");
    }

    assert_eq!(first, repeated);
    assert!(matches!(first.as_str(), "Name 0" | "Name 1"));
}

#[test]
fn unique_draws_stop_when_all_display_names_are_used() {
    let catalog = catalog("system", 1.0, &[1.0, 1.0]);
    let used = HashSet::from(["Name 0".to_owned(), "Name 1".to_owned()]);
    let mut rng = naming_rng(2, SystemId(3), 0);

    let result = choose_name(
        &catalog,
        &NameTarget::system(),
        NameDrawPolicy::Unique,
        &used,
        &BTreeSet::new(),
        &mut rng,
    )
    .expect("valid conditions evaluate");
    assert_eq!(result.map(|selection| selection.name), None);
}

#[test]
fn redraw_policy_keeps_candidates_available_after_they_were_drawn() {
    let catalog = catalog("system", 1.0, &[1.0]);
    let used = HashSet::from(["Name 0".to_owned()]);
    let mut rng = naming_rng(4, SystemId(5), 0);

    let result = choose_name(
        &catalog,
        &NameTarget::system(),
        NameDrawPolicy::AllowRedraws,
        &used,
        &BTreeSet::new(),
        &mut rng,
    )
    .expect("valid conditions evaluate");
    assert_eq!(result.map(|selection| selection.name), Some("Name 0"));
}

#[test]
fn unique_generation_keeps_id_names_after_the_catalog_is_exhausted() {
    let document = r#"{
      "schema_version":1,
      "condition_language":"cel",
      "id":"one-name",
      "title":"One Name",
      "applies_to":{"object_kinds":["system","body"]},
      "sections":[{"entries":[{"id":"only","name":"Only Name","weight":1.0}]}]
    }"#;
    let catalog =
        NameListCatalog::from_json_documents([("one-name.json".to_owned(), document.to_owned())])
            .expect("one-name catalog is valid");
    let mut config = GenerationConfig::default();
    config.overrides.star_count = Some(CountRange::new(1, 1));
    config.overrides.planet_count = Some(CountRange::new(1, 1));
    config.minor_moons.count_per_planet = CountRange::new(0, 0);
    let system = generate_system_with_name_catalog(SystemId(29), 811, &config, &catalog)
        .expect("small system generates with names");
    let default_body_names = system
        .bodies
        .iter()
        .map(|body| body.id.to_string())
        .collect::<Vec<_>>();

    assert_eq!(system.name, "Only Name");
    assert_eq!(system.config.name_draw_policy, NameDrawPolicy::Unique);
    assert_eq!(
        system
            .bodies
            .iter()
            .map(|body| body.name.as_str())
            .collect::<Vec<_>>(),
        default_body_names
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
}

#[test]
fn authored_entry_ids_are_available_to_later_draw_conditions() {
    let document = r#"{
      "schema_version":1,
      "condition_language":"cel",
      "id":"history-test",
      "title":"History Test",
      "applies_to":{"object_kinds":["system","body"]},
      "sections":[{"entries":[
        {"id":"reserved","name":"Reserved","weight":1.0,"when":"target_object_kind == 'system' || !('history-test/reserved' in used_entry_ids)"},
        {"id":"fallback","name":"Fallback","weight":1.0,"when":"target_object_kind == 'body'"}
      ]}]
    }"#;
    let catalog = NameListCatalog::from_json_documents([(
        "history-test.json".to_owned(),
        document.to_owned(),
    )])
    .expect("history-aware catalog is valid");
    let mut config = GenerationConfig::default();
    config.overrides.star_count = Some(CountRange::new(1, 1));
    config.overrides.planet_count = Some(CountRange::new(1, 1));
    config.minor_moons.count_per_planet = CountRange::new(0, 0);

    let system = generate_system_with_name_catalog(SystemId(41), 991, &config, &catalog)
        .expect("history-aware names generate");

    assert_eq!(system.name, "Reserved");
    assert!(system.bodies.iter().any(|body| body.name == "Fallback"));
    assert!(system.bodies.iter().all(|body| body.name != "Reserved"));
}

#[test]
fn weighted_sampling_handles_large_finite_weights_without_sum_overflow() {
    let weights = [f64::MAX, f64::MAX];
    let mut rng = ChaCha8Rng::seed_from_u64(19);

    for _ in 0..64 {
        assert!(weighted_index(&weights, |weight| *weight, &mut rng) < weights.len());
    }
}
