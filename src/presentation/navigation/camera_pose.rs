use bevy::math::DVec3;
use bevy::prelude::{Transform, Vec2, Vec3};

const ORBIT_PITCH_LIMIT_RAD: f32 = 1.45;
pub(super) const MAX_CAMERA_DISTANCE: f32 = 2_000.0;
const MOUSE_ZOOM_LOG_STEP: f32 = 0.18;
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
            distance: 180.0,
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

    pub(super) fn zoom(&mut self, scroll_steps: f32, minimum_distance: f32) {
        self.distance = (self.distance * (-scroll_steps * MOUSE_ZOOM_LOG_STEP).exp())
            .clamp(minimum_distance.max(1.0e-12), MAX_CAMERA_DISTANCE);
    }

    pub(crate) fn screen_axes(self) -> (Vec3, Vec3) {
        let (sin_yaw, cos_yaw) = self.yaw_rad.sin_cos();
        let (sin_pitch, cos_pitch) = self.pitch_rad.sin_cos();
        let right = Vec3::new(cos_yaw, sin_yaw, 0.0);
        let up = Vec3::new(-sin_pitch * sin_yaw, sin_pitch * cos_yaw, cos_pitch);
        (right, up)
    }
}

fn lerp_angle(from: f32, to: f32, amount: f32) -> f32 {
    let delta =
        (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    (from + delta * amount).rem_euclid(std::f32::consts::TAU)
}
