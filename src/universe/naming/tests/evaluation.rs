use super::fixture::{VALID_LIST, gas_giant_target};
use crate::universe::model::BodyKind;
use crate::universe::naming::{NameListCatalog, NameTarget};
#[test]
fn evaluator_applies_scope_conditions_and_inherited_weight_modifiers() {
    let catalog = NameListCatalog::from_json_documents(vec![(
        "fixture.json".to_owned(),
        VALID_LIST.to_owned(),
    )])
    .expect("valid catalog");
    let eligible = catalog
        .eligible_lists(&gas_giant_target())
        .expect("conditions evaluate");

    assert_eq!(eligible.len(), 1);
    assert_eq!(eligible[0].id, "outer-world-myths");
    assert_eq!(
        eligible[0]
            .tags
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["mythological", "ancientworld"]
    );
    assert_eq!(eligible[0].weight, 3.0);
    assert_eq!(eligible[0].entries.len(), 2);
    assert_eq!(eligible[0].entries[0].id, Some("example-name"));
    assert_eq!(eligible[0].entries[0].weight, 3.0);
    assert_eq!(eligible[0].entries[1].id, Some("second-name"));
    assert_eq!(eligible[0].entries[1].weight, 2.0);
}

#[test]
fn evaluator_excludes_nonmatching_targets_and_sections() {
    let catalog = NameListCatalog::from_json_documents(vec![(
        "fixture.json".to_owned(),
        VALID_LIST.to_owned(),
    )])
    .expect("valid catalog");

    assert!(
        catalog
            .eligible_lists(&NameTarget::system())
            .expect("system is a valid target")
            .is_empty()
    );

    let mut rocky_planet = gas_giant_target();
    rocky_planet.body_kind = Some(BodyKind::RockyPlanet);
    assert!(
        catalog
            .eligible_lists(&rocky_planet)
            .expect("conditions evaluate")
            .is_empty()
    );

    let mut close_gas_giant = gas_giant_target();
    close_gas_giant.orbit_semi_major_axis_m = Some(2.0e11);
    assert!(
        catalog
            .eligible_lists(&close_gas_giant)
            .expect("conditions evaluate")
            .is_empty()
    );
}

#[test]
fn evaluator_uses_zero_modifiers_to_exclude_lists_and_entries() {
    let list_excluded = VALID_LIST.replace("\"factor\": 1.5", "\"factor\": 0.0");
    let catalog = NameListCatalog::from_json_documents(vec![(
        "list-excluded.json".to_owned(),
        list_excluded,
    )])
    .expect("zero list modifier is valid");
    assert!(
        catalog
            .eligible_lists(&gas_giant_target())
            .expect("conditions evaluate")
            .is_empty()
    );

    let entry_excluded = VALID_LIST.replace("\"factor\": 0.5", "\"factor\": 0.0");
    let catalog = NameListCatalog::from_json_documents(vec![(
        "entry-excluded.json".to_owned(),
        entry_excluded,
    )])
    .expect("zero entry modifier is valid");
    let eligible = catalog
        .eligible_lists(&gas_giant_target())
        .expect("conditions evaluate");
    assert_eq!(eligible.len(), 1);
    assert_eq!(eligible[0].entries.len(), 1);
    assert_eq!(eligible[0].entries[0].id, Some("second-name"));
}

#[test]
fn body_kind_scope_does_not_filter_an_explicit_system_scope() {
    let system_list = VALID_LIST
        .replace(
            "\"object_kinds\": [\"body\"]",
            "\"object_kinds\": [\"system\", \"body\"]",
        )
        .replace(
            "target_object_kind == 'body'",
            "target_object_kind == 'system'",
        )
        .replace(
            "target_has_orbit && target_orbit_semi_major_axis_m > 1.0e12",
            "true",
        )
        .replace("target_body_kind in ['gas-giant', 'icy-moon']", "true");
    let catalog =
        NameListCatalog::from_json_documents(vec![("fixture.json".to_owned(), system_list)])
            .expect("valid system list");

    assert_eq!(
        catalog
            .eligible_lists(&NameTarget::system())
            .expect("system is eligible")
            .len(),
        1
    );
}

#[test]
fn evaluator_reports_invalid_target_values_and_duplicate_list_ids() {
    let catalog = NameListCatalog::from_json_documents(vec![(
        "fixture.json".to_owned(),
        VALID_LIST.to_owned(),
    )])
    .expect("valid catalog");
    let mut invalid_target = gas_giant_target();
    invalid_target.mass_kg = Some(f64::NAN);
    let error = catalog
        .eligible_lists(&invalid_target)
        .expect_err("nonfinite target value");
    assert!(error.message.contains("must be finite"));

    let duplicate = NameListCatalog::from_json_documents(vec![
        ("one.json".to_owned(), VALID_LIST.to_owned()),
        ("two.json".to_owned(), VALID_LIST.to_owned()),
    ])
    .expect_err("duplicate list id");
    assert!(duplicate.message.contains("duplicate name-list id"));
}
