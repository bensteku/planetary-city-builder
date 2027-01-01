mod assignment;
mod condition;
mod evaluation;
mod loader;
mod schema;
mod target;

#[cfg(test)]
mod tests;

pub(crate) use assignment::assign_generated_names;
pub use condition::NameConditionError;
pub use evaluation::{EligibleNameEntry, EligibleNameList};
pub use loader::{NameListCatalog, NameListError, parse_name_list_json};
pub use schema::{
    NAME_LIST_SCHEMA_VERSION, NameEntry, NameList, NameListSection, NameObjectKind, NameScope,
    NameWeightModifier,
};
pub use target::NameTarget;
