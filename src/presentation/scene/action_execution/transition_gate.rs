use super::super::{
    gizmo_overlay::OverlayPipelineWarmupSignal, interstellar_view::InterstellarViewState,
};
use crate::presentation::{
    DisplayScale,
    actions::{GameAction, PresentationViewMode, ViewTransitionPolicy},
    navigation::NavigationState,
};

const TRANSITION_PHASE_OVERLAP_START: f32 = 0.9;

pub(super) fn should_defer_transition(
    action: GameAction,
    navigation: &mut NavigationState,
    display_scale: &mut DisplayScale,
    view_state: &mut InterstellarViewState,
    overlay_pipeline_warmup: &OverlayPipelineWarmupSignal,
) -> bool {
    let GameAction::SetViewMode {
        mode,
        transition_policy: ViewTransitionPolicy::Animated,
    } = action
    else {
        return false;
    };
    let crosses_view_boundary = match mode {
        PresentationViewMode::System => view_state.is_interstellar(),
        PresentationViewMode::Interstellar => !view_state.is_interstellar(),
    };
    if crosses_view_boundary && mode == PresentationViewMode::System {
        if navigation.return_to_system_overview() {
            return true;
        }
        if !overlay_pipeline_warmup.is_ready() {
            return true;
        }
    }
    if crosses_view_boundary && mode == PresentationViewMode::Interstellar {
        navigation.return_to_system_overview();
        if navigation.overview_return_progress() < TRANSITION_PHASE_OVERLAP_START {
            view_state.set_adaptive_return_pending(false);
            return true;
        }
        display_scale.force_adaptive();
        view_state.set_adaptive_return_pending(true);
        if display_scale
            .mode_transition_progress()
            .is_some_and(|progress| progress < TRANSITION_PHASE_OVERLAP_START)
        {
            return true;
        }
        view_state.set_adaptive_return_pending(false);
    }
    false
}
