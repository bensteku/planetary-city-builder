use super::fixture::{VALID_LIST, parse_valid_list};
use crate::universe::naming::{NAME_LIST_SCHEMA_VERSION, parse_name_list_json};
#[test]
fn parser_accepts_versioned_cel_name_list() {
    let list = parse_valid_list();
    assert_eq!(list.id(), "outer-world-myths");
    assert_eq!(list.title(), "Outer World Myths");
    assert_eq!(list.list_weight(), 2.0);
    assert_eq!(list.sections().len(), 1);
    assert_eq!(list.sections()[0].entries().len(), 2);
    assert_eq!(list.sections()[0].entries()[0].name(), "Example Name");
    assert_eq!(list.sections()[0].entries()[1].name(), "Second Name");
    assert_eq!(NAME_LIST_SCHEMA_VERSION, 1);
}

#[test]
fn parser_defaults_omitted_list_weight_to_one() {
    let source = VALID_LIST.replace("  \"list_weight\": 2.0,\n", "");
    let list = parse_name_list_json("fixture.json", &source).expect("default weight parses");

    assert_eq!(list.list_weight(), 1.0);
}

#[test]
fn parser_rejects_unknown_fields_at_each_schema_level() {
    for (source, expected) in [
        (
            VALID_LIST.replace(
                "\"title\": \"Outer World Myths\",",
                "\"title\": \"Outer World Myths\",\n  \"typo\": true,",
            ),
            "unknown field `typo`",
        ),
        (
            VALID_LIST.replace(
                "\"id\": \"distant\",",
                "\"id\": \"distant\",\n      \"typo\": true,",
            ),
            "unknown field `typo`",
        ),
        (
            VALID_LIST.replace(
                "\"name\": \"Example Name\",",
                "\"name\": \"Example Name\",\n          \"typo\": true,",
            ),
            "unknown field `typo`",
        ),
    ] {
        let error = parse_name_list_json("fixture.json", &source).expect_err("unknown field");
        assert!(error.message.contains(expected), "{error}");
    }
}

#[test]
fn parser_rejects_unsupported_schema_and_condition_languages() {
    let wrong_version = VALID_LIST.replace("\"schema_version\": 1", "\"schema_version\": 2");
    let error = parse_name_list_json("fixture.json", &wrong_version).expect_err("schema version");
    assert!(error.message.contains("schema_version 2 is unsupported"));

    let wrong_language = VALID_LIST.replace(
        "\"condition_language\": \"cel\"",
        "\"condition_language\": \"rego\"",
    );
    let error = parse_name_list_json("fixture.json", &wrong_language).expect_err("language");
    assert!(error.message.contains("unknown variant `rego`"));
}

#[test]
fn parser_rejects_invalid_identifiers_and_duplicate_entry_ids() {
    let invalid_id = VALID_LIST.replace("outer-world-myths", "Bad Name");
    let error = parse_name_list_json("fixture.json", &invalid_id).expect_err("invalid id");
    assert!(
        error
            .message
            .contains("must start with a lowercase ASCII letter")
    );

    let duplicate_entry =
        VALID_LIST.replace("\"id\": \"second-name\",", "\"id\": \"example-name\",");
    let error =
        parse_name_list_json("fixture.json", &duplicate_entry).expect_err("duplicate entry");
    assert!(error.message.contains("duplicate entry id `example-name`"));
}

#[test]
fn parser_rejects_bad_base_weights_and_modifiers() {
    let zero_entry_weight = VALID_LIST.replace("\"weight\": 3.0", "\"weight\": 0.0");
    let error = parse_name_list_json("fixture.json", &zero_entry_weight).expect_err("zero weight");
    assert!(
        error
            .message
            .contains("entry weight must be finite and greater than zero")
    );

    let negative_factor = VALID_LIST.replace("\"factor\": 1.5", "\"factor\": -1.5");
    let error =
        parse_name_list_json("fixture.json", &negative_factor).expect_err("negative factor");
    assert!(
        error
            .message
            .contains("factor at index 0 must be finite and nonnegative")
    );
}

#[test]
fn parser_rejects_body_kind_scope_without_body_object_kind() {
    let invalid_scope = VALID_LIST.replace(
        "\"object_kinds\": [\"body\"]",
        "\"object_kinds\": [\"system\"]",
    );
    let error = parse_name_list_json("fixture.json", &invalid_scope).expect_err("invalid scope");
    assert!(
        error
            .message
            .contains("body_kinds requires object_kinds to include body")
    );
}

#[test]
fn parser_rejects_bad_cel_syntax_unknown_variables_and_non_boolean_results() {
    let syntax_error = VALID_LIST.replace("target_object_kind == 'body'", "target_object_kind ==");
    let error = parse_name_list_json("fixture.json", &syntax_error).expect_err("syntax error");
    assert!(error.message.contains("condition"), "{error}");

    let unknown_variable = VALID_LIST.replace(
        "target_object_kind == 'body'",
        "target_object_knd == 'body'",
    );
    let error =
        parse_name_list_json("fixture.json", &unknown_variable).expect_err("unknown variable");
    assert!(error.message.contains("target_object_knd"), "{error}");

    let non_boolean = VALID_LIST.replace("target_object_kind == 'body'", "target_object_kind");
    let error = parse_name_list_json("fixture.json", &non_boolean).expect_err("nonboolean");
    assert!(error.message.contains("must evaluate to bool"));
}
