use cel_core::MapActivation;

use super::condition::{CompiledCondition, NameConditionError};
use super::schema::{NameList, NameWeightModifier};
use super::target::NameTarget;

#[derive(Clone, Debug, PartialEq)]
pub struct EligibleNameList<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub tags: &'a [String],
    pub weight: f64,
    pub entries: Vec<EligibleNameEntry<'a>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EligibleNameEntry<'a> {
    /// Optional stable identifier supplied by the list author.
    pub id: Option<&'a str>,
    /// Parser-assigned, list-local ordinal. It is not stable across list edits.
    pub runtime_id: u32,
    pub name: &'a str,
    pub weight: f64,
}

pub(super) fn evaluate_list<'a>(
    list: &'a NameList,
    target: &NameTarget,
    activation: &MapActivation,
) -> Result<Option<EligibleNameList<'a>>, NameConditionError> {
    if !list.scope.matches(target.object_kind, target.body_kind)
        || !condition_matches(list.when.as_ref(), activation)?
    {
        return Ok(None);
    }

    let list_weight = apply_modifiers(
        list.list_weight,
        &list.weight_modifiers,
        activation,
        &format!("list `{}` weight", list.id),
    )?;
    if list_weight == 0.0 {
        return Ok(None);
    }

    let mut entries = Vec::new();
    for (section_index, section) in list.sections.iter().enumerate() {
        if !condition_matches(section.when.as_ref(), activation)? {
            continue;
        }
        let section_label = format!("#{}", section_index + 1);
        let section_weight = apply_modifiers(
            1.0,
            &section.weight_modifiers,
            activation,
            &format!("list `{}` section {section_label} weight", list.id),
        )?;
        if section_weight == 0.0 {
            continue;
        }
        for entry in &section.entries {
            if !condition_matches(entry.when.as_ref(), activation)? {
                continue;
            }
            let entry_label = entry.id.as_ref().map_or_else(
                || format!("#{}", entry.runtime_id),
                |id| format!("#{} (`{id}`)", entry.runtime_id),
            );
            let entry_weight = apply_modifiers(
                entry.weight,
                &entry.weight_modifiers,
                activation,
                &format!(
                    "list `{}` section {section_label} entry {entry_label} weight",
                    list.id
                ),
            )?;
            let effective_weight = section_weight * entry_weight;
            if !effective_weight.is_finite() {
                return Err(NameConditionError {
                    location: format!(
                        "list `{}` section {section_label} entry {entry_label}",
                        list.id
                    ),
                    expression: String::new(),
                    message: "effective entry weight overflowed".to_owned(),
                });
            }
            if effective_weight > 0.0 {
                entries.push(EligibleNameEntry {
                    id: entry.id.as_deref(),
                    runtime_id: entry.runtime_id,
                    name: &entry.name,
                    weight: effective_weight,
                });
            }
        }
    }

    if entries.is_empty() {
        return Ok(None);
    }
    Ok(Some(EligibleNameList {
        id: &list.id,
        title: &list.title,
        tags: &list.tags,
        weight: list_weight,
        entries,
    }))
}

fn condition_matches(
    condition: Option<&CompiledCondition>,
    activation: &MapActivation,
) -> Result<bool, NameConditionError> {
    condition.map_or(Ok(true), |condition| condition.evaluate(activation))
}

fn apply_modifiers(
    base_weight: f64,
    modifiers: &[NameWeightModifier],
    activation: &MapActivation,
    location: &str,
) -> Result<f64, NameConditionError> {
    let mut weight = base_weight;
    for modifier in modifiers {
        if modifier.when.evaluate(activation)? {
            weight *= modifier.factor;
            if !weight.is_finite() {
                return Err(NameConditionError {
                    location: location.to_owned(),
                    expression: String::new(),
                    message: "effective weight overflowed".to_owned(),
                });
            }
        }
    }
    Ok(weight)
}
