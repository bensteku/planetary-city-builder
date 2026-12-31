use bevy::prelude::*;

use super::super::state::PresentationState;
use super::super::transition_blend::camera_pullback_progress;
use super::camera::InterstellarCameraSnapshot;
use crate::starfield::StarfieldRotation;

/// Interstellar markers use this envelope radius in interstellar display units (`DU`).
const INTERSTELLAR_MARKER_ENVELOPE_RADIUS_DU: f32 = 0.57;

/// Screen-space and orientation data retained for one cross-view camera path.
#[derive(Clone, Debug)]
pub(super) struct SystemCameraBridge {
    saved_interstellar_pose: InterstellarCameraSnapshot,
    saved_interstellar_transform: Transform,
    marker_screen_position: Vec2,
    marker_forward_depth_interstellar_du: f32,
    system_local_start_rotation: Quat,
}

impl SystemCameraBridge {
    pub(super) fn capture(
        camera: &Camera,
        interstellar_transform: Transform,
        logical_viewport_size: Vec2,
        saved_interstellar_pose: InterstellarCameraSnapshot,
        marker_position: Vec3,
        marker_rotation: StarfieldRotation,
    ) -> Option<Self> {
        if !logical_viewport_size.is_finite()
            || logical_viewport_size.x <= 0.0
            || logical_viewport_size.y <= 0.0
        {
            return None;
        }

        let camera_transform = GlobalTransform::from(interstellar_transform);
        let marker_screen_position = camera
            .world_to_viewport(&camera_transform, marker_position)
            .ok()?
            / logical_viewport_size;
        let marker_forward_depth_interstellar_du = (marker_position
            - interstellar_transform.translation)
            .dot(*interstellar_transform.forward());
        let system_to_galactic = rotation_quat(marker_rotation)?;
        let system_local_start_rotation =
            system_to_galactic.inverse() * interstellar_transform.rotation;

        (marker_screen_position.is_finite()
            && marker_forward_depth_interstellar_du.is_finite()
            && marker_forward_depth_interstellar_du > 0.0
            && system_local_start_rotation.is_finite())
        .then_some(Self {
            saved_interstellar_pose,
            saved_interstellar_transform: interstellar_transform,
            marker_screen_position,
            marker_forward_depth_interstellar_du,
            system_local_start_rotation: system_local_start_rotation.normalize(),
        })
    }

    pub(super) const fn saved_interstellar_pose(&self) -> InterstellarCameraSnapshot {
        self.saved_interstellar_pose
    }

    pub(super) const fn saved_interstellar_transform(&self) -> Transform {
        self.saved_interstellar_transform
    }

    pub(super) fn transform_at(
        &self,
        progress: f32,
        overview_transform: Transform,
        presentation: &PresentationState,
        vertical_fov_rad: f32,
        logical_viewport_size: Vec2,
    ) -> Option<Transform> {
        if progress >= 1.0 {
            return Some(overview_transform);
        }
        if !vertical_fov_rad.is_finite()
            || !(0.0..std::f32::consts::PI).contains(&vertical_fov_rad)
            || !logical_viewport_size.is_finite()
            || logical_viewport_size.x <= 0.0
            || logical_viewport_size.y <= 0.0
        {
            return None;
        }

        // Maps one interstellar DU of marker radius to system-scene display units by matching
        // angular radius; applying it to marker depth yields the corresponding system camera depth.
        let display_unit_scale = system_display_units_per_interstellar_du(presentation)?;
        let start_depth_system_du = self.marker_forward_depth_interstellar_du * display_unit_scale;
        let system_origin = (-presentation.render_frame.origin_display).as_vec3();
        let endpoint_depth_system_du =
            (system_origin - overview_transform.translation).dot(*overview_transform.forward());
        if !start_depth_system_du.is_finite()
            || start_depth_system_du <= 0.0
            || !endpoint_depth_system_du.is_finite()
        {
            return None;
        }

        let linear_progress = camera_pullback_progress(progress);
        let eased_progress = linear_progress * linear_progress * (3.0 - 2.0 * linear_progress);
        let rotation = self
            .system_local_start_rotation
            .slerp(overview_transform.rotation, eased_progress)
            .normalize();
        let depth = (start_depth_system_du.ln()
            + (endpoint_depth_system_du.max(1.0e-5).ln() - start_depth_system_du.ln())
                * eased_progress)
            .exp();
        let screen_position = self
            .marker_screen_position
            .lerp(Vec2::splat(0.5), eased_progress);
        let vertical_tangent = (vertical_fov_rad * 0.5).tan();
        let aspect_ratio = logical_viewport_size.x / logical_viewport_size.y;
        let camera_local_anchor = Vec3::new(
            (screen_position.x * 2.0 - 1.0) * depth * vertical_tangent * aspect_ratio,
            (1.0 - screen_position.y * 2.0) * depth * vertical_tangent,
            -depth,
        );
        let camera_position = system_origin - rotation * camera_local_anchor;
        (camera_position.is_finite() && rotation.is_finite())
            .then_some(Transform::from_translation(camera_position).with_rotation(rotation))
    }
}

fn central_visual_radius(presentation: &PresentationState) -> Option<f32> {
    let radius = presentation
        .bodies
        .iter()
        .enumerate()
        .filter(|(_, body)| body.kind.is_system_center())
        .filter_map(|(index, _)| {
            let position = presentation.system_display_positions.get(index)?;
            let body_radius = *presentation.display_radii.get(index)?;
            Some(position.length() as f32 + body_radius)
        })
        .fold(0.0_f32, f32::max);
    (radius.is_finite() && radius > 0.0).then_some(radius)
}

/// Coordinate scale from interstellar display units (`DU`) to system-view display units (`DU`).
pub(super) fn system_display_units_per_interstellar_du(
    presentation: &PresentationState,
) -> Option<f32> {
    let central_radius = central_visual_radius(presentation)?;
    Some(central_radius / INTERSTELLAR_MARKER_ENVELOPE_RADIUS_DU)
}

fn rotation_quat(rotation: StarfieldRotation) -> Option<Quat> {
    let quaternion = Quat::from_xyzw(
        rotation.x as f32,
        rotation.y as f32,
        rotation.z as f32,
        rotation.w as f32,
    );
    (quaternion.is_finite() && quaternion.length_squared() > f32::EPSILON)
        .then_some(quaternion.normalize())
}
