use std::collections::BTreeSet;

use super::document::{ConditionLanguage, NameListDocument};
use super::validation::{
    compile_modifiers, compile_optional_condition, condition_location, validate_identifier,
    validate_positive_weight, validate_text,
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

    let mut section_ids = BTreeSet::new();
    let mut entry_count = 0;
    let mut sections = Vec::with_capacity(document.sections.len());
    for section in document.sections {
        validate_identifier("section id", &section.id)?;
        if !section_ids.insert(section.id.clone()) {
            return Err(format!("duplicate section id `{}`", section.id));
        }
        if section.entries.is_empty() {
            return Err(format!("section `{}` must contain an entry", section.id));
        }
        entry_count += section.entries.len();
        if entry_count > MAX_NAME_LIST_ENTRIES {
            return Err(format!(
                "entries exceeds the {MAX_NAME_LIST_ENTRIES}-entry limit"
            ));
        }

        let section_id = section.id;
        let section_when = compile_optional_condition(
            compiler,
            section.when,
            condition_location(source_name, &list_id, Some(&section_id), None, "when"),
        )?;
        let section_modifiers = compile_modifiers(
            compiler,
            section.weight_modifiers,
            source_name,
            &list_id,
            Some(&section_id),
            None,
        )?;

        let mut entry_ids = BTreeSet::new();
        let mut entries = Vec::with_capacity(section.entries.len());
        for entry in section.entries {
            validate_identifier("entry id", &entry.id)?;
            if !entry_ids.insert(entry.id.clone()) {
                return Err(format!(
                    "duplicate entry id `{}` in section `{section_id}`",
                    entry.id
                ));
            }
            validate_text("entry name", &entry.name)?;
            validate_positive_weight("entry weight", entry.weight)?;
            let entry_id = entry.id;
            let entry_when = compile_optional_condition(
                compiler,
                entry.when,
                condition_location(
                    source_name,
                    &list_id,
                    Some(&section_id),
                    Some(&entry_id),
                    "when",
                ),
            )?;
            let entry_modifiers = compile_modifiers(
                compiler,
                entry.weight_modifiers,
                source_name,
                &list_id,
                Some(&section_id),
                Some(&entry_id),
            )?;
            entries.push(NameEntry {
                id: entry_id,
                name: entry.name,
                weight: entry.weight,
                when: entry_when,
                weight_modifiers: entry_modifiers,
            });
        }
        sections.push(NameListSection {
            id: section_id,
            when: section_when,
            weight_modifiers: section_modifiers,
            entries,
        });
    }

    Ok(NameList {
        id: list_id,
        title: document.title,
        scope: document.applies_to,
        list_weight: document.list_weight,
        when,
        weight_modifiers,
        sections,
    })
}
