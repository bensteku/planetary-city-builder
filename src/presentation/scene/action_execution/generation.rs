use super::super::starfield_view::StarfieldViewConfig;
use crate::universe::{
    GeneratedSystem, GlobalUniverse, GlobalUniverseSettings, NameListCatalog,
    generate_global_universe, generate_global_universe_with_name_catalog,
};

pub(super) fn build_global_universe_replacement(
    world_seed: u64,
    settings: GlobalUniverseSettings,
    current_system_id: crate::universe::SystemId,
    current_starfield_view: Option<&StarfieldViewConfig>,
    catalog: Option<&NameListCatalog>,
) -> Result<(GlobalUniverse, GeneratedSystem, StarfieldViewConfig), String> {
    let current_starfield_view = current_starfield_view
        .ok_or_else(|| "starfield view configuration is not installed".to_owned())?;
    let generated = if let Some(catalog) = catalog {
        generate_global_universe_with_name_catalog(world_seed, settings, catalog)
    } else {
        generate_global_universe(world_seed, settings)
    };
    let universe =
        generated.map_err(|error| format!("global universe generation failed: {error}"))?;
    let active_system = universe
        .system(current_system_id)
        .or_else(|| universe.systems().next())
        .ok_or_else(|| "generated global universe has no active system".to_owned())?;
    let system = active_system.system().clone();
    let starfield_view = StarfieldViewConfig::new(
        universe.starfield().clone(),
        active_system.localization().starfield_view_input(),
        current_starfield_view.presentation_settings(),
    )
    .map_err(|error| format!("starfield view rebuild failed: {error}"))?;

    Ok((universe, system, starfield_view))
}
