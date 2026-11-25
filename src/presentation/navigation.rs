use bevy::prelude::{Resource, Transform, Vec2, Vec3};

use crate::universe::BodyId;

const ORBIT_PITCH_LIMIT_RAD: f32 = 1.45;
const OVERVIEW_MIN_DISTANCE: f32 = 10.0;
const MAX_CAMERA_DISTANCE: f32 = 500.0;
const MAX_OVERVIEW_PAN_DISTANCE: f32 = 100.0;
const MAX_FOCUS_PAN_DISTANCE: f32 = 10.0;
const FOCUS_TRANSITION_SECONDS: f32 = 0.75;
const MOUSE_ROTATION_TURNS_PER_VIEWPORT: f32 = 0.5;
const MOUSE_ZOOM_LOG_STEP: f32 = 0.18;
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
            2.0 * self.distance * (std::f32::consts::FRAC_PI_4 * 0.5).tan() / viewport_height;
        let (right, up) = self.screen_axes();
        let translation = -right * delta_pixels.x * world_units_per_pixel
            + up * delta_pixels.y * world_units_per_pixel;
        self.target += translation;
        translation
    }

    fn zoom(&mut self, scroll_steps: f32, minimum_distance: f32) {
        self.distance = (self.distance * (-scroll_steps * MOUSE_ZOOM_LOG_STEP).exp())
            .clamp(minimum_distance.max(0.05), MAX_CAMERA_DISTANCE);
    }

    fn screen_axes(self) -> (Vec3, Vec3) {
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
        ) && self
            .focus
            .is_some_and(|current| current.body_id == target.body_id)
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
    ) {
        self.cancel_transition_for_input(anchor_position);
        let old_target = self.pose.target;
        self.pose.pan(delta_pixels, viewport_height);
        if let Some(mut target) = self.focus {
            target.target_offset = (target.target_offset + self.pose.target - old_target)
                .clamp_length_max(MAX_FOCUS_PAN_DISTANCE);
            if let Some(anchor_position) = anchor_position {
                self.pose.target = anchor_position + target.target_offset;
            }
            self.focus = Some(target);
        } else {
            self.pose.target = self.pose.target.clamp_length_max(MAX_OVERVIEW_PAN_DISTANCE);
        }
    }

    pub(crate) fn zoom(&mut self, scroll_steps: f32, anchor_position: Option<Vec3>) {
        self.cancel_transition_for_input(anchor_position);
        let minimum_distance = match self.mode {
            NavigationMode::Overview => OVERVIEW_MIN_DISTANCE,
            NavigationMode::Focused => self
                .focus
                .map_or(OVERVIEW_MIN_DISTANCE, |target| target.minimum_distance),
            NavigationMode::Focusing | NavigationMode::Returning => OVERVIEW_MIN_DISTANCE,
        };
        self.pose.zoom(scroll_steps, minimum_distance);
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

#[derive(Clone, Copy, Debug)]
pub(crate) struct PickRay {
    pub(crate) origin: Vec3,
    pub(crate) direction: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PickCandidate {
    pub(crate) body_id: BodyId,
    pub(crate) center: Vec3,
    pub(crate) radius: f32,
}

/// Select exact ray intersections first, then use a small screen-space target expansion.
pub(crate) fn pick_body(
    ray: PickRay,
    candidates: impl Iterator<Item = PickCandidate> + Clone,
    viewport_height: f32,
    vertical_fov_rad: f32,
    tolerance_pixels: f32,
) -> Option<BodyId> {
    let direction = ray.direction.try_normalize()?;
    let nearest_exact = candidates.clone().fold(None, |best, candidate| {
        match ray_sphere_entry(ray.origin, direction, candidate.center, candidate.radius) {
            Some(distance) => Some(select_nearer(best, (distance, candidate.body_id))),
            None => best,
        }
    });
    if let Some((_, body_id)) = nearest_exact {
        return Some(body_id);
    }

    if viewport_height <= 0.0
        || !viewport_height.is_finite()
        || !vertical_fov_rad.is_finite()
        || !(0.0..std::f32::consts::PI).contains(&vertical_fov_rad)
        || tolerance_pixels <= 0.0
    {
        return None;
    }
    let world_units_per_pixel = 2.0 * (vertical_fov_rad * 0.5).tan() / viewport_height;
    if !world_units_per_pixel.is_finite() || world_units_per_pixel <= 0.0 {
        return None;
    }

    candidates
        .fold(None, |best, candidate| {
            let to_center = candidate.center - ray.origin;
            let along_ray = to_center.dot(direction);
            if along_ray <= 0.0 {
                return best;
            }
            let perpendicular_distance = (to_center - direction * along_ray).length();
            let units_per_pixel_at_depth = world_units_per_pixel * along_ray;
            let expanded_radius = candidate.radius + tolerance_pixels * units_per_pixel_at_depth;
            if perpendicular_distance > expanded_radius {
                return best;
            }

            let normalized_screen_distance = perpendicular_distance / units_per_pixel_at_depth;
            let entry_distance = (along_ray
                - (expanded_radius.powi(2) - perpendicular_distance.powi(2)).sqrt())
            .max(0.0);
            let candidate = (
                normalized_screen_distance,
                entry_distance,
                candidate.body_id,
            );
            Some(match best {
                Some(current) if compare_pick_fallback(current, candidate).is_le() => current,
                _ => candidate,
            })
        })
        .map(|(_, _, body_id)| body_id)
}

fn ray_sphere_entry(origin: Vec3, direction: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let offset = origin - center;
    let projection = offset.dot(direction);
    let discriminant = projection.powi(2) - (offset.length_squared() - radius.powi(2));
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let near = -projection - root;
    let far = -projection + root;
    if near >= 0.0 {
        Some(near)
    } else if far >= 0.0 {
        Some(0.0)
    } else {
        None
    }
}

fn select_nearer(current: Option<(f32, BodyId)>, candidate: (f32, BodyId)) -> (f32, BodyId) {
    match current {
        Some(current)
            if current.0.total_cmp(&candidate.0).is_lt()
                || (current.0.total_cmp(&candidate.0).is_eq() && current.1 <= candidate.1) =>
        {
            current
        }
        _ => candidate,
    }
}

fn compare_pick_fallback(
    left: (f32, f32, BodyId),
    right: (f32, f32, BodyId),
) -> std::cmp::Ordering {
    left.0
        .total_cmp(&right.0)
        .then_with(|| left.1.total_cmp(&right.1))
        .then_with(|| left.2.cmp(&right.2))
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
mod tests {
    use super::*;
    use crate::universe::{BodyPath, SystemId};

    fn body_id(index: u8) -> BodyId {
        BodyId::planet(SystemId(1), index)
    }

    fn focus_target(index: u8, distance: f32) -> FocusTarget {
        FocusTarget {
            body_id: body_id(index),
            anchor_body_id: body_id(index),
            target_offset: Vec3::ZERO,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            distance,
            minimum_distance: 0.5,
        }
    }

    #[test]
    fn camera_pose_orbits_around_the_ecliptic_normal_and_pans_in_its_screen_plane() {
        let mut pose = CameraPose::overview_default();
        let initial_elevation = pose.pitch_rad;
        let initial_position = pose.transform().translation;
        pose.orbit(Vec2::new(-320.0, 0.0), Vec2::new(1280.0, 720.0));
        let camera_transform = pose.transform();
        let turned_position = camera_transform.translation;
        let (screen_right, screen_up) = pose.screen_axes();
        assert!(pose.yaw_rad > 0.0);
        assert_eq!(pose.pitch_rad, initial_elevation);
        assert!((turned_position.z - initial_position.z).abs() < 1.0e-5);
        assert!((camera_transform.rotation * Vec3::X).abs_diff_eq(screen_right, 1.0e-5));
        assert!((camera_transform.rotation * Vec3::Y).abs_diff_eq(screen_up, 1.0e-5));

        pose.orbit(Vec2::new(0.0, 90.0), Vec2::new(1280.0, 720.0));
        assert!(pose.pitch_rad > initial_elevation);

        let translation = pose.pan(Vec2::new(20.0, -10.0), 720.0);
        assert_ne!(translation, Vec3::ZERO);
        assert_eq!(pose.target, translation);
    }

    #[test]
    fn zoom_is_exponential_and_clamped_to_safe_bounds() {
        let mut pose = CameraPose::overview_default();
        pose.zoom(1.0, OVERVIEW_MIN_DISTANCE);
        let once = pose.distance;
        pose.zoom(1.0, OVERVIEW_MIN_DISTANCE);
        assert!((pose.distance / once - once / 180.0).abs() < 1.0e-5);

        pose.zoom(10_000.0, OVERVIEW_MIN_DISTANCE);
        assert_eq!(pose.distance, OVERVIEW_MIN_DISTANCE);
        pose.zoom(-10_000.0, OVERVIEW_MIN_DISTANCE);
        assert_eq!(pose.distance, MAX_CAMERA_DISTANCE);
    }

    #[test]
    fn focus_transition_interpolates_distance_logarithmically() {
        let from = CameraPose {
            distance: 100.0,
            ..CameraPose::overview_default()
        };
        let to = CameraPose {
            distance: 1.0,
            ..CameraPose::overview_default()
        };

        assert!((from.interpolate(to, 0.5).distance - 10.0).abs() < 1.0e-5);
    }

    #[test]
    fn exact_ray_hits_choose_nearest_body_even_if_another_hit_is_larger() {
        let candidates = [
            PickCandidate {
                body_id: body_id(0),
                center: Vec3::new(0.0, 0.0, -5.0),
                radius: 1.0,
            },
            PickCandidate {
                body_id: body_id(1),
                center: Vec3::new(0.0, 0.0, -10.0),
                radius: 3.0,
            },
        ];
        let selected = pick_body(
            PickRay {
                origin: Vec3::ZERO,
                direction: -Vec3::Z,
            },
            candidates.into_iter(),
            720.0,
            std::f32::consts::FRAC_PI_4,
            8.0,
        );

        assert_eq!(selected, Some(body_id(0)));
    }

    #[test]
    fn screen_tolerance_can_select_a_subpixel_moon_without_enlarging_its_visual_radius() {
        let moon = PickCandidate {
            body_id: BodyId {
                system: SystemId(1),
                path: BodyPath::Moon {
                    planet_index: 1,
                    moon_index: 0,
                },
            },
            center: Vec3::new(1.0, 0.0, -180.0),
            radius: 0.12,
        };
        let selected = pick_body(
            PickRay {
                origin: Vec3::ZERO,
                direction: -Vec3::Z,
            },
            std::iter::once(moon),
            720.0,
            std::f32::consts::FRAC_PI_4,
            8.0,
        );

        assert_eq!(selected, Some(moon.body_id));
    }

    #[test]
    fn focus_retargets_from_current_pose_and_return_restores_overview() {
        let mut navigation = NavigationState::default();
        let overview = navigation.pose;
        navigation.start_focus(focus_target(0, 4.0));
        navigation.advance(0.35, Some(Vec3::new(10.0, 0.0, 0.0)));
        let interrupted_pose = navigation.pose;
        navigation.start_focus(focus_target(1, 5.0));
        assert_eq!(navigation.mode, NavigationMode::Focusing);
        assert_eq!(navigation.pose, interrupted_pose);
        navigation.advance(1.0, Some(Vec3::new(20.0, 0.0, 0.0)));
        assert_eq!(navigation.mode, NavigationMode::Focused);
        assert_eq!(navigation.pose.target, Vec3::new(20.0, 0.0, 0.0));

        navigation.return_to_overview();
        navigation.advance(1.0, None);
        assert_eq!(navigation.mode, NavigationMode::Overview);
        assert_eq!(navigation.pose, overview);
    }

    #[test]
    fn user_input_interrupts_focus_without_a_camera_target_jump() {
        let mut navigation = NavigationState::default();
        navigation.start_focus(focus_target(0, 4.0));
        let anchor = Vec3::new(10.0, 0.0, 0.0);
        navigation.advance(0.3, Some(anchor));
        let target_before_input = navigation.pose.target;

        navigation.orbit(Vec2::new(30.0, 0.0), Vec2::new(1280.0, 720.0), Some(anchor));
        assert_eq!(navigation.pose.target, target_before_input);
        assert_eq!(navigation.mode, NavigationMode::Focused);

        let moved_anchor = Vec3::new(12.0, 1.0, 0.0);
        navigation.advance(0.1, Some(moved_anchor));
        assert_eq!(
            navigation.pose.target - moved_anchor,
            target_before_input - anchor
        );
    }

    #[test]
    fn focused_camera_tracks_time_updates_and_missing_targets_return_safely() {
        let mut navigation = NavigationState::default();
        navigation.start_focus(focus_target(0, 4.0));
        navigation.advance(1.0, Some(Vec3::ZERO));
        navigation.advance(0.1, Some(Vec3::new(4.0, 2.0, 0.0)));
        assert_eq!(navigation.pose.target, Vec3::new(4.0, 2.0, 0.0));

        navigation.advance(0.1, None);
        assert_eq!(navigation.mode, NavigationMode::Returning);
        navigation.advance(1.0, None);
        assert_eq!(navigation.mode, NavigationMode::Overview);
    }
}
