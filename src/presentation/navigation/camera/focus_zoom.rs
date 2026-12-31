use super::{NavigationMode, NavigationState};

impl NavigationState {
    pub(crate) fn focused_zoom_range(&self) -> Option<(f32, f32)> {
        let target = self.focus?;
        matches!(
            self.mode,
            NavigationMode::Focusing | NavigationMode::Focused
        )
        .then_some((target.distance, target.minimum_distance))
    }
}
