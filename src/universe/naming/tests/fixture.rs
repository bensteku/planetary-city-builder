use crate::universe::model::BodyKind;
use crate::universe::naming::{NameList, NameObjectKind, NameTarget, parse_name_list_json};
pub(super) const VALID_LIST: &str = r#"
{
  "schema_version": 1,
  "condition_language": "cel",
  "id": "outer-world-myths",
  "title": "Outer World Myths",
  "tags": ["Mythological", "Ancient World"],
  "applies_to": {
    "object_kinds": ["body"],
    "body_kinds": ["gas-giant"]
  },
  "list_weight": 2.0,
  "when": "target_object_kind == 'body'",
  "weight_modifiers": [
    { "when": "target_radius_m > 60000000.0", "factor": 1.5 }
  ],
  "sections": [
    {
      "when": "target_has_orbit && target_orbit_semi_major_axis_m > 1.0e12",
      "weight_modifiers": [
        { "when": "target_orbit_eccentricity > 0.2", "factor": 2.0 }
      ],
      "entries": [
        {
          "id": "example-name",
          "name": "Example Name",
          "weight": 3.0,
          "when": "target_body_kind in ['gas-giant', 'icy-moon']",
          "weight_modifiers": [
            { "when": "target_mass_kg > 1.0e25", "factor": 0.5 }
          ]
        },
        {
          "id": "second-name",
          "name": "Second Name",
          "weight": 1.0
        }
      ]
    }
  ]
}
"#;

pub(super) fn gas_giant_target() -> NameTarget {
    NameTarget {
        object_kind: NameObjectKind::Body,
        body_kind: Some(BodyKind::GasGiant),
        mass_kg: Some(1.0e27),
        radius_m: Some(7.0e7),
        luminosity_w: None,
        orbit_semi_major_axis_m: Some(2.0e12),
        orbit_eccentricity: Some(0.3),
    }
}

pub(super) fn parse_valid_list() -> NameList {
    parse_name_list_json("fixture.json", VALID_LIST).expect("valid fixture parses")
}
