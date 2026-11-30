use bevy::prelude::{Resource, Transform, Vec2, Vec3};

use crate::universe::BodyId;

use super::{
    collision::{clip_camera_motion, move_camera_with_slide},
    picking::PickCandidate,
};

const ORBIT_PITCH_LIMIT_RAD: f32 = 1.45;
const OVERVIEW_MIN_DISTANCE: f32 = 10.0;
const MAX_CAMERA_DISTANCE: f32 = 2_000.0;
const MAX_FOCUS_PAN_DISTANCE: f32 = 10.0;
const FOCUS_TRANSITION_SECONDS: f32 = 0.75;
const MOUSE_ROTATION_TURNS_PER_VIEWPORT: f32 = 1.0;
const MOUSE_ZOOM_LOG_STEP: f32 = 0.18;
// A full-height drag moves the target by half the vertical view span.
const PAN_SPEED_FACTOR: f32 = 0.5;
const DEFAULT_SYSTEM_ELEVATION_RAD: f32 = std::f32::consts::FRAC_PI_6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CameraPose {
    pub(crate) target: Vec3,
    pub(crate) yaw_rad: f32,
    pub(crate) pitch_rad: f32,
    pub(crate) distance: f32,
}

impl CameraPose {
    pub(crate) const fn overview_default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw_rad: 0.0,
            pitch_rad: DEFAULT_SYSTEM_ELEVATION_RAD,
            distance: 180.0,
        }
    }

    pub(crate) fn transform(self) -> Transform {
        let horizontal_distance = self.distance * self.pitch_rad.cos();
        let camera_offset = Vec3::new(
            horizontal_distance * self.yaw_rad.sin(),
            -horizontal_distance * self.yaw_rad.cos(),
            self.distance * self.pitch_rad.sin(),
        );
        Transform::from_translation(self.target + camera_offset).looking_at(self.target, Vec3::Z)
    }

    fn interpolate(self, other: Self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        Self {
            target: self.target.lerp(other.target, amount),
            yaw_rad: lerp_angle(self.yaw_rad, other.yaw_rad, amount),
            pitch_rad: self.pitch_rad + (other.pitch_rad - self.pitch_rad) * amount,
            distance: (self.distance.ln() + (other.distance.ln() - self.distance.ln()) * amount)
                .exp(),
        }
    }

    fn orbit(&mut self, delta_pixels: Vec2, viewport_size: Vec2) {
        if viewport_size.x <= 0.0 || viewport_size.y <= 0.0 {
            return;
        }
        let turn = MOUSE_ROTATION_TURNS_PER_VIEWPORT * std::f32::consts::TAU;
        self.yaw_rad = (self.yaw_rad - delta_pixels.x / viewport_size.x * turn)
            .rem_euclid(std::f32::consts::TAU);
        self.pitch_rad = (self.pitch_rad + delta_pixels.y / viewport_size.y * std::f32::consts::PI)
            .clamp(-ORBIT_PITCH_LIMIT_RAD, ORBIT_PITCH_LIMIT_RAD);
    }

    fn pan(&mut self, delta_pixels: Vec2, viewport_height: f32) -> Vec3 {
        if viewport_height <= 0.0 {
            return Vec3::ZERO;
        }
        let world_units_per_pixel =
            PAN_SPEED_FACTOR * 2.0 * self.distance * (std::f32::consts::FRAC_PI_4 * 0.5).tan()
                / viewport_height;
        let (right, up) = self.screen_axes();
        let translation = -right * delta_pixels.x * world_units_per_pixel
            + up * delta_pixels.y * world_units_per_pixel;
        self.target += translation;
        translation
    }

    fn zoom(&mut self, scroll_steps: f32, minimum_distance: f32) {
        self.distance = (self.distance * (-scroll_steps * MOUSE_ZOOM_LOG_STEP).exp())
            .clamp(minimum_distance.max(1.0e-5), MAX_CAMERA_DISTANCE);
    }

    pub(crate) fn screen_axes(self) -> (Vec3, Vec3) {
        let (sin_yaw, cos_yaw) = self.yaw_rad.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch_rad.sin_cos();
        let right = Vec3::new(cos_yaw, sin_yaw, 0.0);
        let up = Vec3::new(-sin_pitch * sin_yaw, sin_pitch * cos_yaw, cos_pitch);
        (right, up)
    }
}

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
    focus: Option<FocusTarget>,
    overview_pose: Option<CameraPose>,
    overview_target_fraction: Vec3,
    transition: Option<CameraTransition>,
    pub(crate) left_dragged: bool,
    pub(crate) left_drag_accumulated: Vec2,
    pub(crate) left_drag_distance: f32,
}

impl Default for NavigationState {
    fn default() -> Self {
        Self {
            mode: NavigationMode::Overview,
            selected_body: None,
            pose: CameraPose::overview_default(),
            focus: None,
            overview_pose: None,
            overview_target_fraction: Vec3::ZERO,
            transition: None,
            left_dragged: false,
            left_drag_accumulated: Vec2::ZERO,
            left_drag_distance: 0.0,
        }
    }
}

impl NavigationState {
    pub(crate) fn start_focus(&mut self, target: FocusTarget) {
        if matches!(
            self.mode,
            NavigationMode::Focusing | NavigationMode::Focused
        ) && self.focus.is_some_and(|current| current == target)
        {
            return;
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
        if self.mode == NavigationMode::Overview {
            return;
        }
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

        if self.mode == NavigationMode::Focused {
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
        if !system_radius.is_finite() {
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

fn lerp_angle(from: f32, to: f32, amount: f32) -> f32 {
    let delta =
        (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    (from + delta * amount).rem_euclid(std::f32::consts::TAU)
}

fn smoothstep(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
#[path = "camera_tests.rs"]
mod tests;
