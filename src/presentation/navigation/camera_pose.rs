use bevy::math::DVec3;
use bevy::prelude::{Transform, Vec2, Vec3};

const ORBIT_PITCH_LIMIT_RAD: f32 = 1.45;
/// Existing overview range floor and focused-camera cap, in system-scene display units.
pub(super) const BASE_MAX_CAMERA_DISTANCE: f32 = 2_000.0;
/// Initial overview distance for compact systems, in system-scene display units.
const DEFAULT_OVERVIEW_DISTANCE: f32 = 180.0;
/// Maximum full-system diameter as a fraction of the limiting viewport dimension.
const SYSTEM_OVERVIEW_DIAMETER_VIEW_FRACTION: f32 = 0.8;
/// Dimensionless coefficient mapping wheel steps to the natural-log ratio of system-camera distance
/// (display units after / display units before).
pub(crate) const SYSTEM_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP: f32 = 0.18;
// A full-height drag moves the target by half the vertical view span.
const PAN_SPEED_FACTOR: f32 = 0.5;
const DEFAULT_SYSTEM_ELEVATION_RAD: f32 = std::f32::consts::FRAC_PI_6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CameraPose {
    /// High-precision target in system-scene display coordinates (`f64`).
    pub(crate) target: DVec3,
    /// Camera orientation angles in radians.
    pub(crate) yaw_rad: f32,
    pub(crate) pitch_rad: f32,
    /// Camera-to-target distance in display units (`f32`).
    pub(crate) distance: f32,
}

impl CameraPose {
    pub(crate) const fn overview_default() -> Self {
        Self {
            target: DVec3::ZERO,
            yaw_rad: 0.0,
            pitch_rad: DEFAULT_SYSTEM_ELEVATION_RAD,
            distance: DEFAULT_OVERVIEW_DISTANCE,
        }
    }

    /// Build a render-local camera transform after subtracting the display origin in `f64`.
    pub(crate) fn transform(self, origin_display: DVec3) -> Transform {
        let local_target = (self.target - origin_display).as_vec3();
        let horizontal_distance = self.distance * self.pitch_rad.cos();
        let camera_offset = Vec3::new(
            horizontal_distance * self.yaw_rad.sin(),
            -horizontal_distance * self.yaw_rad.cos(),
            self.distance * self.pitch_rad.sin(),
        );
        Transform::from_translation(local_target + camera_offset).looking_at(local_target, Vec3::Z)
    }

    pub(super) fn interpolate(self, other: Self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        Self {
            target: self.target.lerp(other.target, amount as f64),
            yaw_rad: lerp_angle(self.yaw_rad, other.yaw_rad, amount),
            pitch_rad: self.pitch_rad + (other.pitch_rad - self.pitch_rad) * amount,
            distance: (self.distance.ln() + (other.distance.ln() - self.distance.ln()) * amount)
                .exp(),
        }
    }

    pub(super) fn orbit(&mut self, delta_pixels: Vec2, viewport_size: Vec2) {
        if viewport_size.x <= 0.0 || viewport_size.y <= 0.0 {
            return;
        }
        let turn = std::f32::consts::TAU;
        self.yaw_rad = (self.yaw_rad - delta_pixels.x / viewport_size.x * turn)
            .rem_euclid(std::f32::consts::TAU);
        self.pitch_rad = (self.pitch_rad + delta_pixels.y / viewport_size.y * std::f32::consts::PI)
            .clamp(-ORBIT_PITCH_LIMIT_RAD, ORBIT_PITCH_LIMIT_RAD);
    }

    pub(super) fn pan(&mut self, delta_pixels: Vec2, viewport_height: f32) -> Vec3 {
        if viewport_height <= 0.0 {
            return Vec3::ZERO;
        }
        let world_units_per_pixel =
            PAN_SPEED_FACTOR * 2.0 * self.distance * (std::f32::consts::FRAC_PI_4 * 0.5).tan()
                / viewport_height;
        let (right, up) = self.screen_axes();
        let translation = -right * delta_pixels.x * world_units_per_pixel
            + up * delta_pixels.y * world_units_per_pixel;
        self.target += translation.as_dvec3();
        translation
    }

    pub(super) fn zoom(&mut self, scroll_steps: f32, minimum_distance: f32, maximum_distance: f32) {
        let minimum_distance = minimum_distance.max(1.0e-12);
        let maximum_distance = maximum_distance.max(minimum_distance);
        self.distance = (self.distance
            * (-scroll_steps * SYSTEM_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP).exp())
        .clamp(minimum_distance, maximum_distance);
    }

    pub(crate) fn screen_axes(self) -> (Vec3, Vec3) {
        let (sin_yaw, cos_yaw) = self.yaw_rad.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch_rad.sin_cos();
        let right = Vec3::new(cos_yaw, sin_yaw, 0.0);
        let up = Vec3::new(-sin_pitch * sin_yaw, sin_pitch * cos_yaw, cos_pitch);
        (right, up)
    }
}

/// Maximum overview distance needed to fit the mapped system envelope and its current pan offset.
/// The returned distance is in system-scene display units; the view fraction and FOV are dimensionless.
pub(crate) fn overview_max_distance(
    system_pan_radius: f32,
    target: DVec3,
    vertical_fov_rad: f32,
    viewport_size_px: Vec2,
) -> f32 {
    system_fit_distance(
        system_pan_radius,
        target,
        vertical_fov_rad,
        viewport_size_px,
    )
    .map(|distance| distance.max(BASE_MAX_CAMERA_DISTANCE))
    .unwrap_or(BASE_MAX_CAMERA_DISTANCE)
}

/// Returns the natural overview distance in system-scene display units without the zoom-range floor.
pub(crate) fn overview_initial_distance(
    system_pan_radius: f32,
    target: DVec3,
    vertical_fov_rad: f32,
    viewport_size_px: Vec2,
) -> f32 {
    system_fit_distance(
        system_pan_radius,
        target,
        vertical_fov_rad,
        viewport_size_px,
    )
    .map(|distance| distance.max(DEFAULT_OVERVIEW_DISTANCE))
    .unwrap_or(DEFAULT_OVERVIEW_DISTANCE)
}

fn system_fit_distance(
    system_pan_radius: f32,
    target: DVec3,
    vertical_fov_rad: f32,
    viewport_size_px: Vec2,
) -> Option<f32> {
    if !system_pan_radius.is_finite()
        || system_pan_radius < 0.0
        || !target.is_finite()
        || !vertical_fov_rad.is_finite()
        || !viewport_size_px.is_finite()
        || viewport_size_px.x <= 0.0
        || viewport_size_px.y <= 0.0
    {
        return None;
    }

    let vertical_tangent = (vertical_fov_rad * 0.5).tan();
    let aspect_ratio = viewport_size_px.x / viewport_size_px.y;
    let horizontal_tangent = vertical_tangent * aspect_ratio;
    let limiting_tangent = vertical_tangent.min(horizontal_tangent);
    if !limiting_tangent.is_finite() || limiting_tangent <= 0.0 {
        return None;
    }

    let system_extent = f64::from(system_pan_radius) + target.length();
    let limiting_half_angle = (SYSTEM_OVERVIEW_DIAMETER_VIEW_FRACTION * limiting_tangent).atan();
    let required_distance = system_extent / f64::from(limiting_half_angle.sin());
    if !required_distance.is_finite() || required_distance <= 0.0 {
        return None;
    }

    Some(required_distance.min(f64::from(f32::MAX / 16.0)) as f32)
}

fn lerp_angle(from: f32, to: f32, amount: f32) -> f32 {
    let delta =
        (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    (from + delta * amount).rem_euclid(std::f32::consts::TAU)
}
