use super::{
    InterstellarViewState,
    system_lock::{
        INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND, INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP,
        InterstellarSystemLock, SystemSelectionSource, resolve_system_lock,
    },
};
use crate::presentation::{
    actions::{ActionQueue, GameAction, PresentationViewMode},
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::SystemId;
use bevy::prelude::*;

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
        lock.pending_wheel_steps = 0.0;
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
        lock.pending_wheel_steps = 0.0;
        lock.driver = Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction);
        lock.animated_target_progress = Some(0.0);
        lock.last_progress_direction = Some(-1);
        Ok(())
    }

    pub(in crate::presentation::scene) fn queue_transition_wheel(&mut self, wheel_steps: f32) {
        if let Some(lock) = &mut self.system_lock {
            lock.queue_wheel_steps(wheel_steps);
        }
    }

    pub(in crate::presentation::scene) fn set_animated_target(&mut self, target: f32) {
        if let Some(lock) = &mut self.system_lock {
            lock.pending_wheel_steps = 0.0;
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
            let direction = match lock.driver {
                Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction) => lock
                    .animated_target_progress
                    .map(|target| (target - lock.approach_progress).signum())
                    .filter(|direction| *direction != 0.0),
                Some(super::system_lock::InterstellarTransitionDriver::Wheel) => {
                    (lock.pending_wheel_steps != 0.0).then_some(lock.pending_wheel_steps.signum())
                }
                None if lock.approach_progress > 0.0 && lock.approach_progress < 1.0 => None,
                None => None,
            }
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
            lock.pending_wheel_steps = 0.0;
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
    ) -> (f32, f32) {
        if wheel_steps >= 0.0 {
            return (wheel_steps, 0.0);
        }
        let Some(endpoint) = self.system_lock.and_then(|lock| lock.system_overview_pose) else {
            return (0.0, wheel_steps);
        };
        if !current_distance.is_finite() || current_distance >= endpoint.distance {
            return (0.0, wheel_steps);
        }
        let steps_to_endpoint = (current_distance / endpoint.distance).ln()
            / INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP;
        let system_steps = wheel_steps.max(steps_to_endpoint);
        (system_steps, wheel_steps - system_steps)
    }
}

impl InterstellarSystemLock {
    fn new_for_active_system(system_id: SystemId, source: SystemSelectionSource) -> Self {
        Self {
            system_id,
            source,
            center_distance_viewport_heights: None,
            approach_progress: 1.0,
            pending_wheel_steps: 0.0,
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
    mut actions: ResMut<ActionQueue>,
    presentation: Res<super::super::state::PresentationState>,
    mut marker_visibility: Query<&mut Visibility, With<super::marker_catalog::SystemMarker>>,
) {
    let Some(mut lock) = view_state.system_lock else {
        return;
    };
    if view_state.mode == PresentationViewMode::Interstellar {
        if lock.approach_progress <= 0.0 && lock.animated_target_progress == Some(0.0) {
            finish_interstellar_return(&mut view_state, &mut marker_visibility);
            return;
        }
        if lock.approach_progress > 0.0 || lock.pending_wheel_steps <= 0.0 {
            return;
        }
    }

    if view_state.mode == PresentationViewMode::System
        && lock.approach_progress >= 1.0
        && lock.system_overview_pose.is_none()
        && navigation.mode == NavigationMode::Overview
    {
        lock.system_overview_pose = Some(navigation.pose);
    }

    match lock.driver {
        Some(super::system_lock::InterstellarTransitionDriver::Wheel) => {
            if lock.approach_progress >= 1.0 && lock.pending_wheel_steps < 0.0 {
                if navigation.mode != NavigationMode::Overview {
                    if navigation.mode != NavigationMode::Returning {
                        navigation.return_to_overview();
                    }
                    return;
                }
                let Some(endpoint) = lock.system_overview_pose else {
                    lock.system_overview_pose = Some(navigation.pose);
                    view_state.system_lock = Some(lock);
                    return;
                };
                if navigation.pose.distance < endpoint.distance {
                    let needed = (navigation.pose.distance / endpoint.distance).ln()
                        / INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP;
                    let consumed = lock.pending_wheel_steps.max(needed);
                    let maximum_distance = navigation.overview_max_distance();
                    navigation.zoom(
                        consumed,
                        None,
                        presentation.render_frame.origin_display,
                        10.0,
                        maximum_distance,
                        std::iter::empty(),
                    );
                    lock.pending_wheel_steps -= consumed;
                    if navigation.pose.distance < endpoint.distance * (1.0 - 1.0e-5) {
                        view_state.system_lock = Some(lock);
                        return;
                    }
                    if lock.pending_wheel_steps.abs() <= f32::EPSILON {
                        lock.pending_wheel_steps = 0.0;
                        lock.driver = None;
                        view_state.system_lock = Some(lock);
                        return;
                    }
                }
            }

            let old_progress = lock.approach_progress;
            let requested_steps = lock.pending_wheel_steps;
            if requested_steps != 0.0 {
                lock.last_progress_direction = Some(if requested_steps > 0.0 { 1 } else { -1 });
            }
            let requested_progress =
                requested_steps * INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP;
            let maximum_progress_delta =
                INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND * time.delta_secs().max(0.0);
            let frame_progress =
                requested_progress.clamp(-maximum_progress_delta, maximum_progress_delta);
            let new_progress = (old_progress + frame_progress).clamp(0.0, 1.0);
            let consumed_steps =
                (new_progress - old_progress) / INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP;
            let remaining_steps = requested_steps - consumed_steps;
            lock.approach_progress = new_progress;
            lock.pending_wheel_steps = 0.0;

            if new_progress >= 1.0 {
                lock.system_overview_pose = Some(navigation.pose);
                lock.animated_target_progress = None;
                if remaining_steps > f32::EPSILON {
                    if actions.push_local_front(GameAction::ZoomCamera {
                        wheel_steps: remaining_steps,
                    }) {
                        lock.driver = None;
                    } else {
                        lock.pending_wheel_steps = remaining_steps;
                        lock.driver = Some(super::system_lock::InterstellarTransitionDriver::Wheel);
                    }
                } else {
                    lock.driver = None;
                }
            } else if new_progress <= 0.0 {
                if remaining_steps < -f32::EPSILON {
                    if !actions.push_local_front(GameAction::ZoomCamera {
                        wheel_steps: remaining_steps,
                    }) {
                        lock.pending_wheel_steps = remaining_steps;
                        lock.driver = Some(super::system_lock::InterstellarTransitionDriver::Wheel);
                        view_state.system_lock = Some(lock);
                        return;
                    }
                }
                finish_interstellar_return(&mut view_state, &mut marker_visibility);
                return;
            } else if remaining_steps.abs() > f32::EPSILON {
                lock.pending_wheel_steps = remaining_steps;
            } else {
                lock.driver = None;
            }
        }
        Some(super::system_lock::InterstellarTransitionDriver::AnimatedAction) => {
            let Some(target) = lock.animated_target_progress else {
                lock.driver = None;
                view_state.system_lock = Some(lock);
                return;
            };
            if target < lock.approach_progress && navigation.mode != NavigationMode::Overview {
                if navigation.mode != NavigationMode::Returning {
                    navigation.return_to_overview();
                }
                return;
            }
            let delta = INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND * time.delta_secs().max(0.0);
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
        }
        None => return,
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
