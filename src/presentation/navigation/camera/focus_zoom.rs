use super::{NavigationMode, NavigationState};

impl NavigationState {
    pub(crate) fn update_focused_zoom_minimum_distance(&mut self, minimum_distance: f32) {
        if !matches!(
            self.mode,
            NavigationMode::Focusing | NavigationMode::Focused
        ) || !minimum_distance.is_finite()
            || minimum_distance <= 0.0
        {
            return;
        }
        let Some(mut target) = self.focus else {
            return;
        };
        target.minimum_distance = minimum_distance;
        self.focus = Some(target);
    }

    pub(crate) fn focused_zoom_range(&self) -> Option<(f32, f32)> {
        let target = self.focus?;
        matches!(
            self.mode,
            NavigationMode::Focusing | NavigationMode::Focused
        )
        .then_some((target.distance, target.minimum_distance))
    }
}
