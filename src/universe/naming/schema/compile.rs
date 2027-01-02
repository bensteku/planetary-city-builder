use std::collections::BTreeSet;

use super::document::{ConditionLanguage, NameListDocument};
use super::validation::{
    compile_modifiers, compile_optional_condition, condition_location, normalize_tag,
    validate_identifier, validate_positive_weight, validate_text,
};
use super::*;
pub fn compile_document(
    source_name: &str,
    document: NameListDocument,
    compiler: &ConditionCompiler,
) -> Result<NameList, String> {
    if document.schema_version != NAME_LIST_SCHEMA_VERSION {
        return Err(format!(
            "schema_version {} is unsupported; expected {NAME_LIST_SCHEMA_VERSION}",
            document.schema_version
        ));
    }
    match document.condition_language {
        ConditionLanguage::Cel => {}
    }
    validate_identifier("id", &document.id)?;
    validate_text("title", &document.title)?;
    let mut tags = Vec::with_capacity(document.tags.len());
    let mut normalized_tags = BTreeSet::new();
    for (index, source_tag) in document.tags.into_iter().enumerate() {
        let tag = normalize_tag(&source_tag);
        validate_text(&format!("tags[{index}]"), &tag)?;
        if !normalized_tags.insert(tag.clone()) {
            return Err(format!(
                "duplicate tag `{tag}` after whitespace removal and lowercasing"
            ));
        }
        tags.push(tag);
    }
    document.applies_to.validate()?;
    validate_positive_weight("list_weight", document.list_weight)?;
    if document.sections.is_empty() {
        return Err("sections must contain at least one section".to_owned());
    }
    if document.sections.len() > MAX_NAME_LIST_SECTIONS {
        return Err(format!(
            "sections exceeds the {MAX_NAME_LIST_SECTIONS}-section limit"
        ));
    }

    let list_id = document.id;
    let when = compile_optional_condition(
        compiler,
        document.when,
        condition_location(source_name, &list_id, None, None, "when"),
    )?;
    let weight_modifiers = compile_modifiers(
        compiler,
        document.weight_modifiers,
        source_name,
        &list_id,
        None,
        None,
    )?;

    let mut entry_ids = BTreeSet::new();
    let mut entry_count = 0;
    let mut sections = Vec::with_capacity(document.sections.len());
    for (section_index, section) in document.sections.into_iter().enumerate() {
        let section_label = format!("#{}", section_index + 1);
        if section.entries.is_empty() {
            return Err(format!("section {section_label} must contain an entry"));
        }
        let first_runtime_id = entry_count + 1;
        entry_count += section.entries.len();
        if entry_count > MAX_NAME_LIST_ENTRIES {
            return Err(format!(
                "entries exceeds the {MAX_NAME_LIST_ENTRIES}-entry limit"
            ));
        }

        let section_when = compile_optional_condition(
            compiler,
            section.when,
            condition_location(source_name, &list_id, Some(&section_label), None, "when"),
        )?;
        let section_modifiers = compile_modifiers(
            compiler,
            section.weight_modifiers,
            source_name,
            &list_id,
            Some(&section_label),
            None,
        )?;

        let mut entries = Vec::with_capacity(section.entries.len());
        for (entry_index, entry) in section.entries.into_iter().enumerate() {
            if let Some(id) = entry.id.as_deref() {
                validate_identifier("entry id", id)?;
                if !entry_ids.insert(id.to_owned()) {
                    return Err(format!("duplicate entry id `{id}` in list `{list_id}`"));
                }
            }
            validate_text("entry name", &entry.name)?;
            validate_positive_weight("entry weight", entry.weight)?;
            let runtime_id = (first_runtime_id + entry_index) as u32;
            let entry_label = entry.id.as_ref().map_or_else(
                || format!("#{}", entry_index + 1),
                |id| format!("#{} (id `{id}`)", entry_index + 1),
            );
            let entry_when = compile_optional_condition(
                compiler,
                entry.when,
                condition_location(
                    source_name,
                    &list_id,
                    Some(&section_label),
                    Some(&entry_label),
                    "when",
                ),
            )?;
            let entry_modifiers = compile_modifiers(
                compiler,
                entry.weight_modifiers,
                source_name,
                &list_id,
                Some(&section_label),
                Some(&entry_label),
            )?;
            entries.push(NameEntry {
                id: entry.id,
                runtime_id,
                name: entry.name,
                weight: entry.weight,
                when: entry_when,
                weight_modifiers: entry_modifiers,
            });
        }
        sections.push(NameListSection {
            when: section_when,
            weight_modifiers: section_modifiers,
            entries,
        });
    }

    Ok(NameList {
        id: list_id,
        title: document.title,
        tags,
        scope: document.applies_to,
        list_weight: document.list_weight,
        when,
        weight_modifiers,
        sections,
    })
}
