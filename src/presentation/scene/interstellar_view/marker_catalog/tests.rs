use super::*;
use crate::presentation::actions::PresentationViewMode;
use crate::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use crate::universe::{GenerationConfig, GlobalUniverseSettings, generate_global_universe};

fn small_universe() -> GlobalUniverse {
    let settings = GlobalUniverseSettings::new(
        2,
        2,
        GenerationConfig::default(),
        StarfieldGenerationSettings {
            bounds: SphericalStarfieldBounds {
                playable_radius_m: 1.0e6,
                background_gap_m: 100.0,
            },
            source_count: 1,
            population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
            origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
            background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
        },
    )
    .expect("small test settings are valid");
    generate_global_universe(104, settings).expect("small test universe generates")
}

#[test]
fn only_generated_catalog_records_produce_selectable_markers() {
    let universe = small_universe();
    assert_eq!(universe.starfield().synthetic_stars.len(), 1);
    assert!(!universe.starfield().fixtures.is_empty());

    let expected_ids = universe
        .systems()
        .map(GlobalSystemRecord::id)
        .collect::<Vec<_>>();
    let prepared = prepare_system_markers(&universe);
    let marker_ids = prepared
        .iter()
        .map(|marker| marker.system_id)
        .collect::<Vec<_>>();

    assert_eq!(marker_ids, expected_ids);
    assert_eq!(prepared.len(), universe.system_count());
}

#[test]
fn selection_accepts_only_interstellar_catalog_markers_and_clear_is_idempotent() {
    let universe = small_universe();
    let mut view_state = InterstellarViewState {
        marker_records: prepare_system_markers(&universe),
        ..default()
    };
    let selected = view_state.marker_records[0].system_id;
    let missing = SystemId(u64::MAX);

    assert!(!view_state.select_system(selected));
    view_state.set_mode(PresentationViewMode::Interstellar);
    assert!(view_state.select_system(selected));
    assert!(!view_state.select_system(missing));
    assert_eq!(view_state.selected_system_id(), Some(selected));
    view_state.clear_system_selection();
    view_state.clear_system_selection();
    assert_eq!(view_state.selected_system_id(), None);
}

#[test]
fn view_switch_preserves_marker_catalog_and_selected_identity() {
    let universe = small_universe();
    let mut view_state = InterstellarViewState {
        mode: PresentationViewMode::Interstellar,
        marker_records: prepare_system_markers(&universe),
        ..default()
    };
    let marker_ids = view_state
        .marker_records
        .iter()
        .map(|marker| marker.system_id)
        .collect::<Vec<_>>();
    let selected = marker_ids[1];
    assert!(view_state.select_system(selected));

    view_state.set_mode(PresentationViewMode::System);

    assert_eq!(view_state.mode, PresentationViewMode::System);
    assert_eq!(view_state.selected_system_id(), Some(selected));
    assert_eq!(
        view_state
            .marker_records
            .iter()
            .map(|marker| marker.system_id)
            .collect::<Vec<_>>(),
        marker_ids
    );
}
