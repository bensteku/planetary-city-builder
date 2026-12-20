use bevy::prelude::{Resource, Vec2, Vec3};

use crate::presentation::ScaleMode;
use crate::universe::BodyId;

use super::{
    camera_pose::CameraPose,
    collision::{clip_camera_motion, move_camera_with_slide},
    picking::PickCandidate,
};

#[cfg(test)]
use super::camera_pose::MAX_CAMERA_DISTANCE;

const OVERVIEW_MIN_DISTANCE: f32 = 10.0;
const MAX_FOCUS_PAN_DISTANCE: f32 = 10.0;
const FOCUS_TRANSITION_SECONDS: f32 = 0.75;
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FocusTarget {
    pub(crate) body_id: BodyId,
    pub(crate) anchor_body_id: BodyId,
    pub(crate) target_offset: Vec3,
    pub(crate) yaw_rad: f32,
    pub(crate) pitch_rad: f32,
    pub(crate) distance: f32,
    pub(crate) minimum_distance: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NavigationMode {
    Overview,
    Focusing,
    Focused,
    Returning,
}

#[derive(Clone, Copy, Debug)]
enum TransitionDestination {
    Focus(FocusTarget),
    Overview(CameraPose),
}

#[derive(Clone, Copy, Debug)]
struct CameraTransition {
    from: CameraPose,
    destination: TransitionDestination,
    elapsed_seconds: f32,
}

#[derive(Resource, Debug)]
pub(crate) struct NavigationState {
    pub(crate) mode: NavigationMode,
    pub(crate) selected_body: Option<BodyId>,
    pub(crate) pose: CameraPose,
    camera_aim: Option<CameraAim>,
    focus: Option<FocusTarget>,
    overview_pose: Option<CameraPose>,
    overview_target_fraction: Vec3,
    transition: Option<CameraTransition>,
    minor_closeup_restore_scale: Option<ScaleMode>,
    minor_local_origin_display: Option<Vec3>,
    pub(crate) left_dragged: bool,
    pub(crate) left_drag_accumulated: Vec2,
    pub(crate) left_drag_distance: f32,
}

#[derive(Clone, Copy, Debug)]
struct CameraAim {
    body_id: BodyId,
    camera_position: Vec3,
}

impl Default for NavigationState {
    fn default() -> Self {
        Self {
            mode: NavigationMode::Overview,
            selected_body: None,
            pose: CameraPose::overview_default(),
            camera_aim: None,
            focus: None,
            overview_pose: None,
            overview_target_fraction: Vec3::ZERO,
            transition: None,
            minor_closeup_restore_scale: None,
            minor_local_origin_display: None,
            left_dragged: false,
            left_drag_accumulated: Vec2::ZERO,
            left_drag_distance: 0.0,
        }
    }
}

impl NavigationState {
    pub(crate) fn camera_aim_body_id(&self) -> Option<BodyId> {
        self.camera_aim.map(|aim| aim.body_id)
    }

    pub(crate) fn camera_aim_position(&self) -> Option<Vec3> {
        self.camera_aim.map(|aim| aim.camera_position)
    }

    pub(crate) fn set_camera_aim(&mut self, body_id: BodyId, camera_position: Vec3) {
        self.camera_aim = Some(CameraAim {
            body_id,
            camera_position,
        });
    }

    pub(crate) fn clear_camera_aim(&mut self) {
        self.camera_aim = None;
    }

    pub(crate) fn prepare_camera_aim(&mut self, anchor_position: Option<Vec3>) {
        self.cancel_transition_for_input(anchor_position);
    }

    pub(crate) fn start_focus(&mut self, target: FocusTarget) {
        self.clear_camera_aim();
        if matches!(
            self.mode,
            NavigationMode::Focusing | NavigationMode::Focused
        ) && self.focus.is_some_and(|current| current == target)
        {
            return;
        }
        if self.minor_local_origin_display.is_some() {
            self.leave_minor_local_frame();
        }
        if self.overview_pose.is_none() {
            self.overview_pose = Some(self.pose);
        }
        self.selected_body = Some(target.body_id);
        self.focus = Some(target);
        self.transition = Some(CameraTransition {
            from: self.pose,
            destination: TransitionDestination::Focus(target),
            elapsed_seconds: 0.0,
        });
        self.mode = NavigationMode::Focusing;
    }

    pub(crate) fn return_to_overview(&mut self) {
        self.clear_camera_aim();
        if self.mode == NavigationMode::Overview {
            return;
        }
        self.leave_minor_local_frame();
        let overview = self
            .overview_pose
            .unwrap_or_else(CameraPose::overview_default);
        self.transition = Some(CameraTransition {
            from: self.pose,
            destination: TransitionDestination::Overview(overview),
            elapsed_seconds: 0.0,
        });
        self.mode = NavigationMode::Returning;
    }

    pub(crate) fn clear_selection(&mut self) {
        if self.mode == NavigationMode::Overview {
            self.selected_body = None;
        }
    }

    pub(crate) fn transition_anchor(&self) -> Option<BodyId> {
        match self.transition?.destination {
            TransitionDestination::Focus(target) => Some(target.anchor_body_id),
            TransitionDestination::Overview(_) => None,
        }
    }

    pub(crate) fn transition_body(&self) -> Option<BodyId> {
        match self.transition?.destination {
            TransitionDestination::Focus(target) => Some(target.body_id),
            TransitionDestination::Overview(_) => None,
        }
    }

    pub(crate) fn focused_anchor(&self) -> Option<BodyId> {
        if self.mode == NavigationMode::Focused {
            self.focus.map(|target| target.anchor_body_id)
        } else {
            None
        }
    }

    pub(crate) fn focused_body(&self) -> Option<BodyId> {
        if self.mode == NavigationMode::Focused {
            self.focus.map(|target| target.body_id)
        } else {
            None
        }
    }

    pub(crate) fn begin_minor_body_focus(&mut self, target: FocusTarget, restore_scale: ScaleMode) {
        self.minor_closeup_restore_scale
            .get_or_insert(restore_scale);
        self.start_focus(target);
    }

    pub(crate) fn enter_minor_local_frame(&mut self, origin_display: Vec3) {
        if self.minor_local_origin_display.is_none() {
            self.pose.target -= origin_display;
            if let Some(mut aim) = self.camera_aim {
                aim.camera_position -= origin_display;
                self.camera_aim = Some(aim);
            }
            self.minor_local_origin_display = Some(origin_display);
        }
    }

    pub(crate) fn minor_local_origin_display(&self) -> Option<Vec3> {
        self.minor_local_origin_display
    }

    pub(crate) fn update_minor_local_origin_display(&mut self, origin_display: Vec3) {
        if let Some(previous_origin) = self.minor_local_origin_display {
            if let Some(mut aim) = self.camera_aim {
                let coordinate_shift = previous_origin - origin_display;
                aim.camera_position += coordinate_shift;
                self.pose.target += coordinate_shift;
                self.camera_aim = Some(aim);
            }
            self.minor_local_origin_display = Some(origin_display);
        }
    }

    pub(crate) fn minor_closeup_restore_scale(&self) -> Option<ScaleMode> {
        self.minor_closeup_restore_scale
    }

    pub(crate) fn set_minor_closeup_restore_scale(&mut self, scale: ScaleMode) {
        if self.minor_closeup_restore_scale.is_some() {
            self.minor_closeup_restore_scale = Some(scale);
        }
    }

    pub(crate) fn take_minor_closeup_restore_scale(&mut self) -> Option<ScaleMode> {
        self.minor_closeup_restore_scale.take()
    }

    pub(crate) fn end_minor_body_closeup(&mut self) -> Option<ScaleMode> {
        self.leave_minor_local_frame();
        self.minor_closeup_restore_scale.take()
    }

    fn leave_minor_local_frame(&mut self) {
        if let Some(origin_display) = self.minor_local_origin_display.take() {
            self.pose.target += origin_display;
            if let Some(mut aim) = self.camera_aim {
                aim.camera_position += origin_display;
                self.camera_aim = Some(aim);
            }
        }
    }

    pub(crate) fn advance(&mut self, delta_seconds: f32, anchor_position: Option<Vec3>) {
        if let Some(mut transition) = self.transition {
            let target_pose = match transition.destination {
                TransitionDestination::Focus(target) => {
                    let Some(anchor_position) = anchor_position else {
                        self.transition = None;
                        self.selected_body = None;
                        self.return_to_overview();
                        return;
                    };
                    CameraPose {
                        target: anchor_position + target.target_offset,
                        yaw_rad: target.yaw_rad,
                        pitch_rad: target.pitch_rad,
                        distance: target.distance,
                    }
                }
                TransitionDestination::Overview(pose) => pose,
            };

            transition.elapsed_seconds =
                (transition.elapsed_seconds + delta_seconds.max(0.0)).min(FOCUS_TRANSITION_SECONDS);
            let linear_amount = transition.elapsed_seconds / FOCUS_TRANSITION_SECONDS;
            self.pose = transition
                .from
                .interpolate(target_pose, smoothstep(linear_amount));

            if linear_amount >= 1.0 {
                match transition.destination {
                    TransitionDestination::Focus(target) => {
                        self.mode = NavigationMode::Focused;
                        self.focus = Some(target);
                        if let Some(anchor_position) = anchor_position {
                            self.pose.target = anchor_position + target.target_offset;
                        }
                    }
                    TransitionDestination::Overview(pose) => {
                        self.mode = NavigationMode::Overview;
                        self.pose = pose;
                        self.focus = None;
                        self.overview_pose = None;
                    }
                }
                self.transition = None;
            } else {
                self.transition = Some(transition);
            }
            return;
        }

        if self.mode == NavigationMode::Focused && self.camera_aim.is_none() {
            let Some(target) = self.focus else {
                self.return_to_overview();
                return;
            };
            let Some(anchor_position) = anchor_position else {
                self.selected_body = None;
                self.return_to_overview();
                return;
            };
            self.pose.target = anchor_position + target.target_offset;
        }
    }

    pub(crate) fn orbit(
        &mut self,
        delta_pixels: Vec2,
        viewport_size: Vec2,
        anchor_position: Option<Vec3>,
    ) {
        self.clear_camera_aim();
        self.cancel_transition_for_input(anchor_position);
        self.pose.orbit(delta_pixels, viewport_size);
    }

    pub(crate) fn pan(
        &mut self,
        delta_pixels: Vec2,
        viewport_height: f32,
        anchor_position: Option<Vec3>,
        overview_pan_radius: f32,
        obstacles: impl Iterator<Item = PickCandidate> + Clone,
    ) {
        self.clear_camera_aim();
        self.cancel_transition_for_input(anchor_position);
        let old_camera_position = self.pose.transform().translation;
        let old_target = self.pose.target;
        self.pose.pan(delta_pixels, viewport_height);
        if let Some(mut target) = self.focus {
            let max_focus_pan_distance = (self.pose.distance * 0.25).min(MAX_FOCUS_PAN_DISTANCE);
            target.target_offset = (target.target_offset + self.pose.target - old_target)
                .clamp_length_max(max_focus_pan_distance);
            if let Some(anchor_position) = anchor_position {
                self.pose.target = anchor_position + target.target_offset;
            }
            self.focus = Some(target);
        } else {
            self.pose.target = self
                .pose
                .target
                .clamp_length_max(overview_pan_radius.max(0.0));
        }

        let requested_camera_position = self.pose.transform().translation;
        let requested_delta = requested_camera_position - old_camera_position;
        let allowed_camera_position =
            move_camera_with_slide(old_camera_position, requested_delta, obstacles);
        let correction = allowed_camera_position - requested_camera_position;
        self.pose.target += correction;
        if let Some(mut target) = self.focus {
            target.target_offset += correction;
            self.focus = Some(target);
        } else {
            self.pose.target = self
                .pose
                .target
                .clamp_length_max(overview_pan_radius.max(0.0));
            self.update_overview_target_fraction(overview_pan_radius);
        }
    }

    pub(crate) fn zoom(
        &mut self,
        scroll_steps: f32,
        anchor_position: Option<Vec3>,
        overview_minimum_distance: f32,
        obstacles: impl Iterator<Item = PickCandidate> + Clone,
    ) {
        self.clear_camera_aim();
        self.cancel_transition_for_input(anchor_position);
        let minimum_distance = match self.mode {
            NavigationMode::Overview => overview_minimum_distance,
            NavigationMode::Focused => self
                .focus
                .map_or(OVERVIEW_MIN_DISTANCE, |target| target.minimum_distance),
            NavigationMode::Focusing | NavigationMode::Returning => overview_minimum_distance,
        };
        let old_distance = self.pose.distance;
        let old_camera_position = self.pose.transform().translation;
        self.pose.zoom(scroll_steps, minimum_distance);
        let requested_delta = self.pose.transform().translation - old_camera_position;
        let allowed_delta = clip_camera_motion(old_camera_position, requested_delta, obstacles);
        let requested_length = requested_delta.length();
        if requested_length > 0.0 {
            let allowed_fraction =
                (allowed_delta.dot(requested_delta) / requested_length.powi(2)).clamp(0.0, 1.0);
            self.pose.distance =
                old_distance + (self.pose.distance - old_distance) * allowed_fraction;
        }
    }

    pub(crate) fn update_overview_target_for_system(&mut self, system_radius: f32) {
        if self.camera_aim.is_some() || !system_radius.is_finite() {
            return;
        }
        let target = self.overview_target_fraction * system_radius.max(0.0);
        match self.mode {
            NavigationMode::Overview => self.pose.target = target,
            NavigationMode::Returning => {
                if let Some(mut overview_pose) = self.overview_pose {
                    overview_pose.target = target;
                    self.overview_pose = Some(overview_pose);
                }
                if let Some(mut transition) = self.transition
                    && let TransitionDestination::Overview(mut pose) = transition.destination
                {
                    pose.target = target;
                    transition.destination = TransitionDestination::Overview(pose);
                    self.transition = Some(transition);
                }
            }
            NavigationMode::Focusing | NavigationMode::Focused => {}
        }
    }

    fn update_overview_target_fraction(&mut self, system_radius: f32) {
        if system_radius.is_finite() && system_radius > 0.0 {
            self.overview_target_fraction =
                (self.pose.target / system_radius).clamp_length_max(1.0);
        } else {
            self.overview_target_fraction = Vec3::ZERO;
        }
    }

    fn cancel_transition_for_input(&mut self, anchor_position: Option<Vec3>) {
        if self.transition.is_none() {
            return;
        }
        self.transition = None;
        match self.mode {
            NavigationMode::Focusing => {
                self.mode = NavigationMode::Focused;
                if let Some(mut focus) = self.focus {
                    focus.target_offset = anchor_position
                        .map(|position| self.pose.target - position)
                        .unwrap_or(Vec3::ZERO);
                    self.focus = Some(focus);
                }
            }
            NavigationMode::Returning => {
                self.mode = NavigationMode::Overview;
                self.focus = None;
                self.overview_pose = None;
            }
            NavigationMode::Overview | NavigationMode::Focused => {}
        }
    }
}

fn smoothstep(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
