use super::{FOCUS_TRANSITION_SECONDS, NavigationMode, NavigationState, TransitionDestination};

impl NavigationState {
    /// Normalized time through the current return to the system overview.
    pub(crate) fn overview_return_progress(&self) -> f32 {
        if self.mode == NavigationMode::Overview {
            return 1.0;
        }
        if self.mode != NavigationMode::Returning {
            return 0.0;
        }
        let Some(transition) = self.transition else {
            return 0.0;
        };
        if !matches!(transition.destination, TransitionDestination::Overview(_)) {
            return 0.0;
        }
        (transition.elapsed_seconds / FOCUS_TRANSITION_SECONDS).clamp(0.0, 1.0)
    }
}
