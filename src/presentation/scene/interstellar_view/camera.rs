use super::super::interstellar_placement::SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS;
use bevy::{
    math::DVec3,
    prelude::{Transform, Vec2, Vec3},
};

const MIN_CAMERA_DISTANCE_DU: f64 = 0.5;
const MAX_CAMERA_DISTANCE_DU: f64 = 180_000.0;
const MAX_CAMERA_TARGET_RADIUS_DU: f64 = 60_000.0;
const MIN_INTERSTELLAR_CAMERA_DISTANCE_DU: f64 = 12.0;
const CAMERA_FRAME_MARGIN_DU: f64 = 2.0;
/// Dimensionless fraction of the full mapped catalog extent used by initial camera framing.
pub(in crate::presentation) const INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION: f64 = 0.80;
/// Startup camera begins on the anti-core side and looks toward Galactic +X.
const DEFAULT_CAMERA_YAW_RAD: f64 = std::f64::consts::PI;
/// Elevation above the Galactic XY plane; 20 degrees favors the coreward horizon view.
const DEFAULT_CAMERA_PITCH_RAD: f64 = 20.0 * std::f64::consts::PI / 180.0;
const GALACTIC_NORTH_CAMERA_UP: Vec3 = Vec3::Z;
const ORBIT_PITCH_LIMIT_RAD: f64 = 1.45;
/// Dimensionless coefficient mapping wheel steps to the natural-log ratio of interstellar camera
/// distance (`DU` after / `DU` before).
pub(in crate::presentation) const INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP: f64 = 0.08;
/// Fraction of the vertical view span moved by a full-height drag.
const PAN_VIEW_SPAN_FRACTION: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct InterstellarCameraSnapshot {
    pub(in crate::presentation) target_du: DVec3,
    pub(in crate::presentation) yaw_rad: f64,
    pub(in crate::presentation) pitch_rad: f64,
    pub(in crate::presentation) distance_du: f64,
}

#[derive(Clone, Copy, Debug)]
struct InterstellarCameraPose {
    target_du: DVec3,
    yaw_rad: f64,
    pitch_rad: f64,
    distance_du: f64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct InterstellarCamera {
    pose: Option<InterstellarCameraPose>,
}

impl InterstellarCamera {
    pub(super) fn transform(
        &mut self,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> (Transform, f32) {
        let pose = *self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        let transform = transform_from_pose(pose);
        let far_plane = (pose.distance_du
            + catalog_extent_du
            + pose.target_du.length()
            + CAMERA_FRAME_MARGIN_DU) as f32;
        (transform, far_plane)
    }

    pub(super) fn transform_at_distance(
        &mut self,
        distance_du: f64,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> Transform {
        let mut pose = *self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        pose.distance_du = distance_du;
        transform_from_pose(pose)
    }

    pub(super) fn distance_after_zoom(
        &mut self,
        wheel_steps: f32,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> f64 {
        let pose = self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        (pose.distance_du
            * (-f64::from(wheel_steps) * INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP).exp())
        .clamp(MIN_CAMERA_DISTANCE_DU, MAX_CAMERA_DISTANCE_DU)
    }

    pub(super) fn current_distance_du(
        &mut self,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> f64 {
        self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio)
            .distance_du
    }

    pub(super) fn current_target_du(
        &mut self,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> DVec3 {
        self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio)
            .target_du
    }

    pub(super) fn set_target_du(&mut self, target_du: DVec3) {
        if let Some(pose) = &mut self.pose {
            pose.target_du = target_du.clamp_length_max(MAX_CAMERA_TARGET_RADIUS_DU);
        }
    }

    pub(super) fn orbit(
        &mut self,
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
    ) {
        if viewport_physical_px.x <= 0.0 || viewport_physical_px.y <= 0.0 {
            return;
        }
        let pose = self.ensure_pose(
            catalog_extent_du,
            vertical_fov_rad,
            viewport_physical_px.x / viewport_physical_px.y,
        );
        pose.yaw_rad = (pose.yaw_rad
            - f64::from(delta_physical_px.x / viewport_physical_px.x) * std::f64::consts::TAU)
            .rem_euclid(std::f64::consts::TAU);
        pose.pitch_rad = (pose.pitch_rad
            + f64::from(delta_physical_px.y / viewport_physical_px.y) * std::f64::consts::PI)
            .clamp(-ORBIT_PITCH_LIMIT_RAD, ORBIT_PITCH_LIMIT_RAD);
    }

    pub(super) fn pan(
        &mut self,
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
    ) {
        if viewport_physical_px.x <= 0.0 || viewport_physical_px.y <= 0.0 {
            return;
        }
        let aspect_ratio = viewport_physical_px.x / viewport_physical_px.y;
        self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        let (camera_transform, _) =
            self.transform(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        let pose = self
            .pose
            .as_mut()
            .expect("interstellar camera pose initialized");
        // Convert physical viewport pixels into display units in the interstellar camera frame.
        let world_du_per_physical_pixel = PAN_VIEW_SPAN_FRACTION
            * 2.0
            * pose.distance_du
            * f64::from((vertical_fov_rad * 0.5).tan())
            / f64::from(viewport_physical_px.y);
        let right = camera_transform.rotation * Vec3::X;
        let up = camera_transform.rotation * Vec3::Y;
        let translation = -right * delta_physical_px.x * world_du_per_physical_pixel as f32
            + up * delta_physical_px.y * world_du_per_physical_pixel as f32;
        pose.target_du =
            (pose.target_du + translation.as_dvec3()).clamp_length_max(MAX_CAMERA_TARGET_RADIUS_DU);
    }

    pub(super) fn zoom(
        &mut self,
        wheel_steps: f32,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) {
        let pose = self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        pose.distance_du = (pose.distance_du
            * (-f64::from(wheel_steps) * INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP).exp())
        .clamp(MIN_CAMERA_DISTANCE_DU, MAX_CAMERA_DISTANCE_DU);
    }

    pub(super) fn zoom_to_system_lock(
        &mut self,
        wheel_steps: f32,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
        lock_distance_du: f64,
    ) -> bool {
        let pose = self.ensure_pose(catalog_extent_du, vertical_fov_rad, aspect_ratio);
        let requested_distance_du = (pose.distance_du
            * (-f64::from(wheel_steps) * INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP).exp())
        .clamp(MIN_CAMERA_DISTANCE_DU, MAX_CAMERA_DISTANCE_DU);

        if wheel_steps <= 0.0 {
            pose.distance_du = requested_distance_du;
            return false;
        }
        if pose.distance_du <= lock_distance_du {
            pose.distance_du = lock_distance_du;
            return true;
        }
        if requested_distance_du > lock_distance_du {
            pose.distance_du = requested_distance_du;
            return false;
        }

        pose.distance_du = lock_distance_du;
        true
    }

    pub(super) fn snapshot(&self) -> Option<InterstellarCameraSnapshot> {
        self.pose.map(|pose| InterstellarCameraSnapshot {
            target_du: pose.target_du,
            yaw_rad: pose.yaw_rad,
            pitch_rad: pose.pitch_rad,
            distance_du: pose.distance_du,
        })
    }

    pub(super) fn restore(&mut self, snapshot: InterstellarCameraSnapshot) {
        self.pose = Some(InterstellarCameraPose {
            target_du: snapshot.target_du,
            yaw_rad: snapshot.yaw_rad,
            pitch_rad: snapshot.pitch_rad,
            distance_du: snapshot.distance_du,
        });
    }

    pub(super) fn reset(&mut self) {
        self.pose = None;
    }

    fn ensure_pose(
        &mut self,
        catalog_extent_du: f64,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> &mut InterstellarCameraPose {
        if self.pose.is_none() {
            self.pose = Some(InterstellarCameraPose {
                target_du: DVec3::ZERO,
                yaw_rad: DEFAULT_CAMERA_YAW_RAD,
                pitch_rad: DEFAULT_CAMERA_PITCH_RAD,
                distance_du: fitted_camera_distance(
                    catalog_extent_du,
                    vertical_fov_rad,
                    aspect_ratio,
                ),
            });
        }
        self.pose
            .as_mut()
            .expect("interstellar camera pose initialized")
    }
}

fn transform_from_pose(pose: InterstellarCameraPose) -> Transform {
    let target = pose.target_du.as_vec3();
    let distance = pose.distance_du as f32;
    let (sin_yaw, cos_yaw) = (pose.yaw_rad as f32).sin_cos();
    let (sin_pitch, cos_pitch) = (pose.pitch_rad as f32).sin_cos();
    let offset = Vec3::new(
        distance * cos_pitch * cos_yaw,
        distance * cos_pitch * sin_yaw,
        distance * sin_pitch,
    );
    Transform::from_translation(target + offset).looking_at(target, GALACTIC_NORTH_CAMERA_UP)
}

fn fitted_camera_distance(catalog_extent_du: f64, vertical_fov_rad: f32, aspect_ratio: f32) -> f64 {
    let half_vertical_fov = vertical_fov_rad.clamp(0.05, std::f32::consts::PI - 0.05) * 0.5;
    let horizontal_fov = 2.0 * (half_vertical_fov.tan() * aspect_ratio.max(0.1)).atan();
    let half_narrow_fov = half_vertical_fov.min(horizontal_fov * 0.5).clamp(0.02, 1.5);
    let marker_cloud_radius_du = ((catalog_extent_du
        + SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS)
        * INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION)
        .max(SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS);
    (marker_cloud_radius_du / f64::from(half_narrow_fov.sin()) + CAMERA_FRAME_MARGIN_DU)
        .max(MIN_INTERSTELLAR_CAMERA_DISTANCE_DU)
        .clamp(MIN_CAMERA_DISTANCE_DU, MAX_CAMERA_DISTANCE_DU)
}

#[cfg(test)]
mod tests;
