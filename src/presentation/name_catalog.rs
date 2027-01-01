use bevy::prelude::Resource;

use crate::universe::NameListCatalog;

/// Validated editable name lists shared by generation actions for the current application run.
#[derive(Resource)]
pub struct NameListCatalogResource {
    catalog: NameListCatalog,
}

impl NameListCatalogResource {
    pub fn new(catalog: NameListCatalog) -> Self {
        Self { catalog }
    }

    pub fn catalog(&self) -> &NameListCatalog {
        &self.catalog
    }
}
