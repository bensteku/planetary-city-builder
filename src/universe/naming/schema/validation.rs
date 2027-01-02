use super::document::WeightModifierDocument;
use super::{MAX_IDENTIFIER_BYTES, MAX_NAME_TEXT_CHARS, NameWeightModifier};
use crate::universe::naming::condition::{CompiledCondition, ConditionCompiler};
pub(super) fn compile_optional_condition(
    compiler: &ConditionCompiler,
    source: Option<String>,
    location: String,
) -> Result<Option<CompiledCondition>, String> {
    source
        .map(|source| compiler.compile(&source, location))
        .transpose()
}

pub(super) fn compile_modifiers(
    compiler: &ConditionCompiler,
    modifiers: Vec<WeightModifierDocument>,
    source_name: &str,
    list_id: &str,
    section_label: Option<&str>,
    entry_label: Option<&str>,
) -> Result<Vec<NameWeightModifier>, String> {
    modifiers
        .into_iter()
        .enumerate()
        .map(|(index, modifier)| {
            if !modifier.factor.is_finite() || modifier.factor < 0.0 {
                return Err(format!(
                    "weight modifier factor at index {index} must be finite and nonnegative"
                ));
            }
            let location = condition_location(
                source_name,
                list_id,
                section_label,
                entry_label,
                &format!("weight_modifiers[{index}].when"),
            );
            let when = compiler.compile(&modifier.when, location)?;
            Ok(NameWeightModifier {
                when,
                factor: modifier.factor,
            })
        })
        .collect()
}

pub(super) fn condition_location(
    source_name: &str,
    list_id: &str,
    section_label: Option<&str>,
    entry_label: Option<&str>,
    field: &str,
) -> String {
    let mut location = format!("{source_name} list `{list_id}`");
    if let Some(section_label) = section_label {
        location.push_str(&format!(" section {section_label}"));
    }
    if let Some(entry_label) = entry_label {
        location.push_str(&format!(" entry {entry_label}"));
    }
    location.push_str(&format!(" field `{field}`"));
    location
}

pub(super) fn validate_identifier(field: &str, value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > MAX_IDENTIFIER_BYTES
        || !value.bytes().enumerate().all(|(index, byte)| match byte {
            b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' => true,
            b'.' if index > 0 => true,
            _ => false,
        })
        || !value.as_bytes()[0].is_ascii_lowercase()
    {
        return Err(format!(
            "{field} `{value}` must start with a lowercase ASCII letter and contain only lowercase letters, digits, `.`, `_`, or `-` (maximum {MAX_IDENTIFIER_BYTES} bytes)"
        ));
    }
    Ok(())
}

pub(super) fn validate_text(field: &str, value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed != value
        || value.chars().count() > MAX_NAME_TEXT_CHARS
        || value.chars().any(char::is_control)
    {
        return Err(format!(
            "{field} must be trimmed, nonempty, contain no control characters, and use at most {MAX_NAME_TEXT_CHARS} Unicode scalar values"
        ));
    }
    Ok(())
}

pub(super) fn normalize_tag(value: &str) -> String {
    value
        .chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn validate_positive_weight(field: &str, weight: f64) -> Result<(), String> {
    if !weight.is_finite() || weight <= 0.0 {
        return Err(format!("{field} must be finite and greater than zero"));
    }
    Ok(())
}
