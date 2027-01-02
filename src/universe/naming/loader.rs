use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::from_str;

use super::condition::{ConditionCompiler, NameConditionError};
use super::evaluation::{EligibleNameList, evaluate_list};
use super::schema::{
    MAX_NAME_LIST_BYTES, MAX_NAME_LIST_CATALOG_BYTES, MAX_NAME_LIST_FILES, NameList,
    NameListDocument, compile_document,
};
use super::target::NameTarget;

/// A parsed, validated and CEL-compiled collection of name lists.
#[derive(Debug)]
pub struct NameListCatalog {
    lists: Vec<NameList>,
}

impl NameListCatalog {
    /// Loads top-level `*.json` files from `directory`, in stable path order.
    pub fn load_from_dir(directory: impl AsRef<Path>) -> Result<Self, NameListError> {
        let directory = directory.as_ref();
        let read_dir = fs::read_dir(directory).map_err(|error| {
            NameListError::new(directory.display().to_string(), error.to_string())
        })?;
        let mut paths = Vec::new();
        for item in read_dir {
            let item = item.map_err(|error| {
                NameListError::new(directory.display().to_string(), error.to_string())
            })?;
            let path = item.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
            {
                paths.push(path);
            }
        }
        paths.sort();
        if paths.len() > MAX_NAME_LIST_FILES {
            return Err(NameListError::new(
                directory.display().to_string(),
                format!("contains more than the {MAX_NAME_LIST_FILES}-file limit"),
            ));
        }

        let mut documents = Vec::with_capacity(paths.len());
        let mut total_bytes = 0;
        for path in paths {
            let source_name = path.display().to_string();
            let mut file = fs::File::open(&path)
                .map_err(|error| NameListError::new(source_name.clone(), error.to_string()))?;
            let mut bytes = Vec::with_capacity(MAX_NAME_LIST_BYTES + 1);
            file.by_ref()
                .take((MAX_NAME_LIST_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
                .map_err(|error| NameListError::new(source_name.clone(), error.to_string()))?;
            if bytes.len() > MAX_NAME_LIST_BYTES {
                return Err(NameListError::new(
                    source_name,
                    format!("file exceeds the {MAX_NAME_LIST_BYTES}-byte limit"),
                ));
            }
            total_bytes += bytes.len();
            if total_bytes > MAX_NAME_LIST_CATALOG_BYTES {
                return Err(NameListError::new(
                    source_name,
                    format!(
                        "catalog exceeds the {MAX_NAME_LIST_CATALOG_BYTES}-byte total input limit"
                    ),
                ));
            }
            let source = String::from_utf8(bytes)
                .map_err(|error| NameListError::new(source_name.clone(), error.to_string()))?;
            documents.push((source_name, source));
        }
        Self::from_json_documents(documents)
    }

    /// Parses a sequence of `(source name, JSON document)` pairs.
    pub fn from_json_documents(
        documents: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, NameListError> {
        let compiler = ConditionCompiler::new();
        let mut lists = Vec::new();
        let mut ids = BTreeSet::new();
        let mut total_bytes = 0;
        for (source_name, source) in documents {
            if source.len() > MAX_NAME_LIST_BYTES {
                return Err(NameListError::new(
                    source_name,
                    format!("file exceeds the {MAX_NAME_LIST_BYTES}-byte limit"),
                ));
            }
            total_bytes += source.len();
            if total_bytes > MAX_NAME_LIST_CATALOG_BYTES {
                return Err(NameListError::new(
                    source_name,
                    format!(
                        "catalog exceeds the {MAX_NAME_LIST_CATALOG_BYTES}-byte total input limit"
                    ),
                ));
            }
            let list = parse_with_compiler(&source_name, &source, &compiler)?;
            if !ids.insert(list.id().to_owned()) {
                return Err(NameListError::new(
                    source_name,
                    format!("duplicate name-list id `{}`", list.id()),
                ));
            }
            lists.push(list);
            if lists.len() > MAX_NAME_LIST_FILES {
                return Err(NameListError::new(
                    "name-list catalog",
                    format!("contains more than the {MAX_NAME_LIST_FILES}-file limit"),
                ));
            }
        }
        lists.sort_by(|left, right| left.id().cmp(right.id()));
        Ok(Self { lists })
    }

    pub fn lists(&self) -> &[NameList] {
        &self.lists
    }

    pub fn list(&self, id: &str) -> Option<&NameList> {
        self.lists
            .binary_search_by(|list| list.id().cmp(id))
            .ok()
            .map(|index| &self.lists[index])
    }

    /// Returns eligible lists and entries with their effective weights for one target.
    pub fn eligible_lists(
        &self,
        target: &NameTarget,
    ) -> Result<Vec<EligibleNameList<'_>>, NameConditionError> {
        self.eligible_lists_with_used_entry_ids(target, &BTreeSet::new())
    }

    pub(super) fn eligible_lists_with_used_entry_ids(
        &self,
        target: &NameTarget,
        used_entry_ids: &BTreeSet<String>,
    ) -> Result<Vec<EligibleNameList<'_>>, NameConditionError> {
        let activation =
            target
                .activation(used_entry_ids)
                .map_err(|message| NameConditionError {
                    location: "naming target".to_owned(),
                    expression: String::new(),
                    message,
                })?;
        self.lists
            .iter()
            .map(|list| evaluate_list(list, target, &activation))
            .collect::<Result<Vec<_>, _>>()
            .map(|eligible| eligible.into_iter().flatten().collect())
    }
}

/// Parses and compiles one JSON name-list document.
pub fn parse_name_list_json(
    source_name: impl Into<String>,
    source: &str,
) -> Result<NameList, NameListError> {
    let source_name = source_name.into();
    if source.len() > MAX_NAME_LIST_BYTES {
        return Err(NameListError::new(
            source_name,
            format!("file exceeds the {MAX_NAME_LIST_BYTES}-byte limit"),
        ));
    }
    parse_with_compiler(&source_name, source, &ConditionCompiler::new())
}

fn parse_with_compiler(
    source_name: &str,
    source: &str,
    compiler: &ConditionCompiler,
) -> Result<NameList, NameListError> {
    let document: NameListDocument =
        from_str(source).map_err(|error| NameListError::new(source_name, error.to_string()))?;
    compile_document(source_name, document, compiler)
        .map_err(|error| NameListError::new(source_name, error))
}

/// Error from reading, parsing, validating or compiling a name-list file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NameListError {
    pub source_name: String,
    pub message: String,
}

impl NameListError {
    fn new(source_name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            source_name: source_name.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for NameListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.source_name, self.message)
    }
}

impl std::error::Error for NameListError {}
