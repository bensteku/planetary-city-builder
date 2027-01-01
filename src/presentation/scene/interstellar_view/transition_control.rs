use super::{
    InterstellarViewState,
    system_lock::{
        INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND, InterstellarSystemLock, SystemSelectionSource,
        resolve_system_lock,
    },
};
use crate::presentation::{
    actions::PresentationViewMode,
    navigation::{NavigationMode, NavigationState, SYSTEM_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP},
};
use crate::universe::SystemId;
use bevy::prelude::*;

/// Maximum real-time frame interval, in seconds, applied to each camera-transition step.
const MAX_INTERSTELLAR_TRANSITION_DELTA_SECONDS: f32 = 1.0 / 30.0;

impl InterstellarViewState {
    pub(in crate::presentation::scene) fn begin_animated_entry(
        &mut self,
        camera: &Camera,
        viewport_size: Vec2,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> Result<(SystemId, bool), String> {
        let created_lock = self.system_lock.is_none();
        if created_lock {
            let (interstellar_transform, _) = self.camera_transform(vertical_fov_rad, aspect_ratio);
            let lock = resolve_system_lock(
                camera,
                &GlobalTransform::from(interstellar_transform),
                viewport_size,
                self.catalog_center_du,
                &self.marker_records,
                self.selected_system_id.zip(self.selected_system_source),
                self.soft_acquisition,
            )
            .ok_or_else(|| {
                "no generated system can be targeted from the current view".to_owned()
            })?;
            if !self.capture_system_camera_bridge(
                camera,
                interstellar_transform,
                viewport_size,
                lock.system_id,
            ) {
                return Err(format!(
                    "could not capture the camera bridge for system {}",
                    lock.system_id.0
                ));
            }
            self.system_lock = Some(lock);
        }

        let lock = self
            .system_lock
            .as_mut()
            .expect("animated entry creates or reuses a system lock");
        lock.driver = Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction);
        lock.animated_target_progress = Some(1.0);
        lock.last_progress_direction = Some(1);
        Ok((lock.system_id, created_lock))
    }

    pub(in crate::presentation::scene) fn begin_animated_return(
        &mut self,
        camera: &Camera,
        viewport_size: Vec2,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
        system_id: SystemId,
    ) -> Result<(), String> {
        if self.system_lock.is_none() {
            let (interstellar_transform, _) = self.camera_transform(vertical_fov_rad, aspect_ratio);
            if !self
                .marker_records
                .iter()
                .any(|marker| marker.system_id == system_id)
            {
                return Err(format!(
                    "active system {} has no interstellar marker",
                    system_id.0
                ));
            }
            if !self.capture_system_camera_bridge(
                camera,
                interstellar_transform,
                viewport_size,
                system_id,
            ) {
                return Err(format!(
                    "could not capture the camera bridge for system {}",
                    system_id.0
                ));
            }
            let source = if self.selected_system_id == Some(system_id) {
                self.selected_system_source
                    .unwrap_or(SystemSelectionSource::Automatic)
            } else {
                SystemSelectionSource::Automatic
            };
            self.system_lock = Some(InterstellarSystemLock::new_for_active_system(
                system_id, source,
            ));
        }

        let lock = self
            .system_lock
            .as_mut()
            .expect("animated return creates or reuses a system lock");
        if lock.system_id != system_id {
            return Err(format!(
                "locked system {} does not match active system {}",
                lock.system_id.0, system_id.0
            ));
        }
        lock.driver = Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction);
        lock.animated_target_progress = Some(0.0);
        lock.last_progress_direction = Some(-1);
        Ok(())
    }

    pub(in crate::presentation::scene) fn set_animated_target(&mut self, target: f32) {
        if let Some(lock) = &mut self.system_lock {
            lock.driver = Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction);
            lock.animated_target_progress = Some(target.clamp(0.0, 1.0));
            let direction = (target - lock.approach_progress).signum();
            if direction != 0.0 {
                lock.last_progress_direction = Some(if direction > 0.0 { 1 } else { -1 });
            }
        }
    }

    pub(in crate::presentation::scene) fn opposite_view_mode(&self) -> PresentationViewMode {
        if let Some(lock) = self.system_lock {
            let direction = lock
                .animated_target_progress
                .filter(|_| lock.driver.is_some())
                .map(|target| (target - lock.approach_progress).signum())
                .filter(|direction| *direction != 0.0)
                .or_else(|| {
                    (lock.approach_progress > 0.0 && lock.approach_progress < 1.0)
                        .then_some(
                            lock.last_progress_direction
                                .map(f32::from)
                                .unwrap_or_default(),
                        )
                        .filter(|direction| *direction != 0.0)
                });
            if let Some(direction) = direction {
                return if direction > 0.0 {
                    PresentationViewMode::Interstellar
                } else {
                    PresentationViewMode::System
                };
            }
        }
        match self.mode {
            PresentationViewMode::System => PresentationViewMode::Interstellar,
            PresentationViewMode::Interstellar => PresentationViewMode::System,
        }
    }

    pub(in crate::presentation::scene) fn cancel_unprepared_animated_lock(&mut self) {
        self.system_lock = None;
        self.clear_system_camera_bridge();
        self.prepared_system_handoff = None;
        self.prepared_selection_for = None;
        self.prepared_selection_before = None;
    }

    pub(in crate::presentation::scene) fn set_immediate_transition_endpoint(
        &mut self,
        mode: PresentationViewMode,
    ) {
        if let Some(lock) = &mut self.system_lock {
            lock.animated_target_progress = None;
            lock.driver = None;
            lock.approach_progress = match mode {
                PresentationViewMode::System => 1.0,
                PresentationViewMode::Interstellar => 0.0,
            };
        }
        if mode == PresentationViewMode::Interstellar {
            self.set_mode(mode);
            self.system_lock = None;
            self.prepared_system_handoff = None;
            self.prepared_selection_for = None;
            self.prepared_selection_before = None;
        } else {
            self.set_mode(mode);
        }
    }

    pub(in crate::presentation::scene) fn split_system_zoom_out(
        &self,
        wheel_steps: f32,
        current_distance: f32,
        overview_max_distance: f32,
    ) -> f32 {
        if wheel_steps >= 0.0 {
            return wheel_steps;
        }
        if self
            .system_lock
            .and_then(|lock| lock.system_overview_pose)
            .is_none()
        {
            return 0.0;
        }
        if !current_distance.is_finite()
            || !overview_max_distance.is_finite()
            || overview_max_distance <= 0.0
            || current_distance >= overview_max_distance
        {
            return 0.0;
        }
        let steps_to_endpoint = (current_distance / overview_max_distance).ln()
            / SYSTEM_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP;
        wheel_steps.max(steps_to_endpoint)
    }

    pub(in crate::presentation::scene) fn waiting_at_system_entry_threshold(&self) -> bool {
        self.system_lock
            .is_some_and(|lock| lock.approach_progress <= 0.0 && lock.driver.is_none())
    }

    pub(in crate::presentation::scene) fn at_system_return_threshold(
        &self,
        current_distance: f32,
        overview_max_distance: f32,
    ) -> bool {
        self.system_lock.is_some_and(|lock| {
            lock.approach_progress >= 1.0
                && lock.driver.is_none()
                && lock.system_overview_pose.is_some()
                && overview_max_distance.is_finite()
                && overview_max_distance > 0.0
                && current_distance >= overview_max_distance * (1.0 - 1.0e-5)
        })
    }
}

impl InterstellarSystemLock {
    fn new_for_active_system(system_id: SystemId, source: SystemSelectionSource) -> Self {
        Self {
            system_id,
            source,
            center_distance_viewport_heights: None,
            approach_progress: 1.0,
            driver: None,
            animated_target_progress: None,
            system_overview_pose: None,
            last_progress_direction: None,
        }
    }
}

pub(in crate::presentation::scene) fn advance_interstellar_transition(
    time: Res<Time<Real>>,
    mut view_state: ResMut<InterstellarViewState>,
    mut navigation: ResMut<NavigationState>,
    mut marker_visibility: Query<&mut Visibility, With<super::marker_catalog::SystemMarker>>,
) {
    let Some(mut lock) = view_state.system_lock else {
        return;
    };
    if view_state.mode == PresentationViewMode::Interstellar
        && lock.approach_progress <= 0.0
        && lock.animated_target_progress == Some(0.0)
    {
        finish_interstellar_return(&mut view_state, &mut marker_visibility);
        return;
    }

    if view_state.mode == PresentationViewMode::System
        && lock.system_overview_pose.is_none()
        && navigation.mode == NavigationMode::Overview
    {
        lock.system_overview_pose = Some(navigation.pose);
    }

    if lock.driver.is_none() {
        return;
    }
    let Some(target) = lock.animated_target_progress else {
        lock.driver = None;
        view_state.system_lock = Some(lock);
        return;
    };
    if target < lock.approach_progress && navigation.mode == NavigationMode::Returning {
        navigation.return_to_system_overview();
    }
    if target < lock.approach_progress
        && !matches!(
            navigation.mode,
            NavigationMode::Overview | NavigationMode::Returning
        )
    {
        navigation.return_to_overview();
        return;
    }

    let delta_seconds = time
        .delta_secs()
        .max(0.0)
        .min(MAX_INTERSTELLAR_TRANSITION_DELTA_SECONDS);
    let delta = INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND * delta_seconds;
    let direction = (target - lock.approach_progress).signum();
    if direction != 0.0 {
        lock.last_progress_direction = Some(if direction > 0.0 { 1 } else { -1 });
    }
    lock.approach_progress = (lock.approach_progress + direction * delta)
        .clamp(0.0, 1.0)
        .clamp(
            target.min(lock.approach_progress),
            target.max(lock.approach_progress),
        );
    if (lock.approach_progress - target).abs() <= f32::EPSILON {
        lock.approach_progress = target;
        lock.driver = None;
        lock.animated_target_progress = None;
        if target >= 1.0 {
            lock.system_overview_pose = Some(navigation.pose);
        } else {
            finish_interstellar_return(&mut view_state, &mut marker_visibility);
            return;
        }
    }
    view_state.system_lock = Some(lock);
}
fn finish_interstellar_return(
    view_state: &mut InterstellarViewState,
    marker_visibility: &mut Query<&mut Visibility, With<super::marker_catalog::SystemMarker>>,
) {
    view_state.set_mode(PresentationViewMode::Interstellar);
    for mut visibility in marker_visibility.iter_mut() {
        *visibility = Visibility::Visible;
    }
    view_state.system_lock = None;
    view_state.prepared_system_handoff = None;
    view_state.prepared_selection_for = None;
    view_state.prepared_selection_before = None;
}
