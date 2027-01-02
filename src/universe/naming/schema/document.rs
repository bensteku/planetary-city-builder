use serde::Deserialize;

use super::NameScope;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameListDocument {
    pub schema_version: u32,
    pub condition_language: ConditionLanguage,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub applies_to: NameScope,
    #[serde(default = "default_weight")]
    pub list_weight: f64,
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub weight_modifiers: Vec<WeightModifierDocument>,
    pub sections: Vec<NameListSectionDocument>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ConditionLanguage {
    Cel,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameListSectionDocument {
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub weight_modifiers: Vec<WeightModifierDocument>,
    pub entries: Vec<NameEntryDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NameEntryDocument {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    pub weight: f64,
    #[serde(default)]
    pub when: Option<String>,
    #[serde(default)]
    pub weight_modifiers: Vec<WeightModifierDocument>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightModifierDocument {
    pub when: String,
    pub factor: f64,
}

fn default_weight() -> f64 {
    1.0
}
