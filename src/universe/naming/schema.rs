use serde::Deserialize;

use super::condition::{CompiledCondition, ConditionCompiler};
use crate::universe::model::BodyKind;

pub const NAME_LIST_SCHEMA_VERSION: u32 = 1;

pub(super) const MAX_NAME_LIST_BYTES: usize = 2 * 1024 * 1024;
pub(super) const MAX_NAME_LIST_CATALOG_BYTES: usize = 32 * 1024 * 1024;
pub(super) const MAX_NAME_LIST_FILES: usize = 256;
pub(super) const MAX_NAME_LIST_SECTIONS: usize = 128;
pub(super) const MAX_NAME_LIST_ENTRIES: usize = 10_000;
pub(super) const MAX_NAME_TEXT_CHARS: usize = 128;
pub(super) const MAX_IDENTIFIER_BYTES: usize = 96;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum NameObjectKind {
    System,
    Body,
}

impl NameObjectKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Body => "body",
        }
    }
}

/// Coarse target restrictions applied before evaluating CEL conditions.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NameScope {
    pub object_kinds: Vec<NameObjectKind>,
    #[serde(default)]
    pub body_kinds: Vec<BodyKind>,
}

impl NameScope {
    pub(super) fn validate(&self) -> Result<(), String> {
        if self.object_kinds.is_empty() {
            return Err("applies_to.object_kinds must contain at least one value".to_owned());
        }
        if has_duplicates(&self.object_kinds) {
            return Err("applies_to.object_kinds contains a duplicate".to_owned());
        }
        if has_duplicates(&self.body_kinds) {
            return Err("applies_to.body_kinds contains a duplicate".to_owned());
        }
        if !self.body_kinds.is_empty() && !self.object_kinds.contains(&NameObjectKind::Body) {
            return Err("applies_to.body_kinds requires object_kinds to include body".to_owned());
        }
        Ok(())
    }

    pub(super) fn matches(&self, target_kind: NameObjectKind, body_kind: Option<BodyKind>) -> bool {
        if !self.object_kinds.contains(&target_kind) {
            return false;
        }
        match target_kind {
            NameObjectKind::System => true,
            NameObjectKind::Body => {
                self.body_kinds.is_empty()
                    || body_kind.is_some_and(|kind| self.body_kinds.contains(&kind))
            }
        }
    }
}

#[derive(Debug)]
pub struct NameList {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) tags: Vec<String>,
    pub(super) scope: NameScope,
    pub(super) list_weight: f64,
    pub(super) when: Option<CompiledCondition>,
    pub(super) weight_modifiers: Vec<NameWeightModifier>,
    pub(super) sections: Vec<NameListSection>,
}

impl NameList {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    pub fn scope(&self) -> &NameScope {
        &self.scope
    }

    pub fn list_weight(&self) -> f64 {
        self.list_weight
    }

    pub fn sections(&self) -> &[NameListSection] {
        &self.sections
    }
}

#[derive(Debug)]
pub struct NameListSection {
    pub(super) when: Option<CompiledCondition>,
    pub(super) weight_modifiers: Vec<NameWeightModifier>,
    pub(super) entries: Vec<NameEntry>,
}

impl NameListSection {
    pub fn entries(&self) -> &[NameEntry] {
        &self.entries
    }
}

#[derive(Debug)]
pub struct NameEntry {
    pub(super) id: Option<String>,
    pub(super) runtime_id: u32,
    pub(super) name: String,
    pub(super) weight: f64,
    pub(super) when: Option<CompiledCondition>,
    pub(super) weight_modifiers: Vec<NameWeightModifier>,
}

impl NameEntry {
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    pub fn runtime_id(&self) -> u32 {
        self.runtime_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn weight(&self) -> f64 {
        self.weight
    }
}

#[derive(Debug)]
pub struct NameWeightModifier {
    pub(super) when: CompiledCondition,
    pub(super) factor: f64,
}

impl NameWeightModifier {
    pub fn factor(&self) -> f64 {
        self.factor
    }
}

mod compile;
mod document;
mod validation;

pub(super) use compile::compile_document;
pub(super) use document::NameListDocument;

pub(super) fn has_duplicates<T: PartialEq>(values: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(index, value)| values[..index].contains(value))
}
