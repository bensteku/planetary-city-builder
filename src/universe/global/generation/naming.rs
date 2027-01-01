use crate::universe::{
    GlobalCatalogGenerationError, GlobalSystemRecord, GlobalUniverse,
    GlobalUniverseGenerationError, GlobalUniverseSettings, NameListCatalog,
};

/// Build global placement, starfield data and systems whose names are drawn from `catalog`.
pub fn generate_global_universe_with_name_catalog(
    world_seed: u64,
    settings: GlobalUniverseSettings,
    catalog: &NameListCatalog,
) -> Result<GlobalUniverse, GlobalUniverseGenerationError> {
    super::generate_global_universe_impl(world_seed, settings, Some(catalog))
}

/// Build all configured systems in catalog-index order and assign names from `catalog`.
pub fn generate_global_system_catalog_with_name_catalog(
    world_seed: u64,
    settings: GlobalUniverseSettings,
    catalog: &NameListCatalog,
) -> Result<Vec<GlobalSystemRecord>, GlobalCatalogGenerationError> {
    super::generate_global_system_catalog_impl(world_seed, settings, Some(catalog))
}

/// Generate one catalog slot and assign names from `catalog`.
pub fn generate_global_system_record_with_name_catalog(
    world_seed: u64,
    catalog_index: u32,
    settings: GlobalUniverseSettings,
    catalog: &NameListCatalog,
) -> Result<GlobalSystemRecord, GlobalCatalogGenerationError> {
    super::generate_global_system_record_impl(world_seed, catalog_index, settings, Some(catalog))
}
