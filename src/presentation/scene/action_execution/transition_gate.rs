use super::super::{
    gizmo_overlay::OverlayPipelineWarmupSignal, interstellar_view::InterstellarViewState,
};
use crate::presentation::{
    DisplayScale,
    actions::{GameAction, PresentationViewMode, ViewTransitionPolicy},
    navigation::NavigationState,
};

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
    if crosses_view_boundary && navigation.return_to_system_overview() {
        return true;
    }
    if crosses_view_boundary
        && mode == PresentationViewMode::System
        && !overlay_pipeline_warmup.is_ready()
    {
        return true;
    }
    if crosses_view_boundary && mode == PresentationViewMode::Interstellar {
        display_scale.force_adaptive();
        if display_scale.mode_transition_progress().is_some() {
            view_state.set_adaptive_return_pending(true);
            return true;
        }
        view_state.set_adaptive_return_pending(false);
    }
    false
}
