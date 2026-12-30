use super::*;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use crate::universe::{
    GenerationConfig, GlobalUniverseError, MAX_GLOBAL_RETAINED_RECORD_BYTES,
    MAX_GLOBAL_SYSTEM_COUNT,
};

fn settings(
    system_count: u32,
    system_generation: GenerationConfig,
) -> Result<GlobalUniverseSettings, GlobalUniverseError> {
    GlobalUniverseSettings::new(
        system_count,
        MAX_GLOBAL_SYSTEM_COUNT,
        system_generation,
        StarfieldGenerationSettings {
            bounds: SphericalStarfieldBounds {
                playable_radius_m: 1.0e6,
                background_gap_m: 100.0,
            },
            source_count: 0,
            population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
            origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
            background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
        },
    )
}

#[test]
fn measured_default_target_fits_both_catalog_budgets() {
    let settings = settings(MAX_GLOBAL_SYSTEM_COUNT, GenerationConfig::default())
        .expect("1,024 systems with default generation settings fit preflight budgets");
    let estimate = settings.resource_estimate().expect("validated estimate");

    assert!(estimate.estimated_retained_record_bytes <= MAX_GLOBAL_RETAINED_RECORD_BYTES);
    assert!(estimate.deterministic_work_units <= MAX_GLOBAL_GENERATION_WORK_UNITS);
}

#[test]
fn catalog_estimates_scale_linearly_with_requested_population() {
    let one = estimate(settings(1, GenerationConfig::default()).expect("one-system settings"))
        .expect("one-system estimate");
    let two = estimate(settings(2, GenerationConfig::default()).expect("two-system settings"))
        .expect("two-system estimate");

    let catalog_map_header = size_of::<BTreeMap<SystemId, GlobalSystemRecord>>() as u64;
    assert_eq!(
        two.estimated_retained_record_bytes - one.estimated_retained_record_bytes,
        one.estimated_retained_record_bytes - catalog_map_header
    );
    assert_eq!(
        two.deterministic_work_units,
        one.deterministic_work_units * 2
    );
}

#[test]
fn maximum_grid_population_exceeding_record_budget_is_rejected_before_generation() {
    let mut system_generation = GenerationConfig::default();
    system_generation.habitability_screen.cells_per_side = 256;

    let result = settings(MAX_GLOBAL_SYSTEM_COUNT, system_generation);

    assert!(matches!(
        result,
        Err(GlobalUniverseError::CatalogRetainedRecordBudgetExceeded { .. })
    ));
}

#[test]
fn high_grid_catalog_that_fits_memory_can_exceed_work_budget() {
    let mut system_generation = GenerationConfig::default();
    system_generation.habitability_screen.cells_per_side = 256;

    let result = settings(300, system_generation);

    assert!(matches!(
        result,
        Err(GlobalUniverseError::CatalogWorkBudgetExceeded { .. })
    ));
}
