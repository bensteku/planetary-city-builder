use bevy::prelude::*;

use super::super::state::PresentationState;
use super::super::transition_blend::camera_pullback_progress;
use super::marker_catalog::SystemMarkerDerivation;
use super::{InterstellarViewState, camera::InterstellarCameraSnapshot};
use crate::starfield::StarfieldRotation;
use crate::universe::{BodyId, SystemId};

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
    represented_center_body_ids: Vec<BodyId>,
}

impl InterstellarViewState {
    pub(in crate::presentation::scene) fn capture_system_camera_bridge(
        &mut self,
        camera: &Camera,
        interstellar_transform: Transform,
        logical_viewport_size: Vec2,
        system_id: SystemId,
    ) -> bool {
        let Some(snapshot) = self.camera.snapshot() else {
            return false;
        };
        let Some(marker) = self
            .marker_records
            .iter()
            .find(|marker| marker.system_id == system_id)
        else {
            return false;
        };
        let Some(bridge) = capture_marker_bridge(
            camera,
            interstellar_transform,
            logical_viewport_size,
            snapshot,
            marker,
            self.catalog_center_du,
        ) else {
            return false;
        };
        self.system_camera_bridge = Some(bridge);
        true
    }

    pub(super) fn refresh_locked_camera_bridge(
        &mut self,
        camera: &Camera,
        logical_viewport_size: Vec2,
        vertical_fov_rad: f32,
    ) {
        let Some(lock) = self
            .system_lock
            .filter(|lock| lock.approach_progress == 0.0)
        else {
            return;
        };
        let aspect_ratio = logical_viewport_size.x / logical_viewport_size.y.max(1.0);
        let (transform, _) = self
            .camera
            .transform(self.extent_du, vertical_fov_rad, aspect_ratio);
        self.capture_system_camera_bridge(camera, transform, logical_viewport_size, lock.system_id);
    }

    pub(in crate::presentation::scene) fn system_camera_bridge_transform(
        &mut self,
        progress: f32,
        overview_transform: Transform,
        presentation: &PresentationState,
        vertical_fov_rad: f32,
        logical_viewport_size: Vec2,
    ) -> Option<Transform> {
        self.system_camera_bridge.as_mut()?.transform_at(
            progress,
            overview_transform,
            presentation,
            vertical_fov_rad,
            logical_viewport_size,
        )
    }
}

fn capture_marker_bridge(
    camera: &Camera,
    interstellar_transform: Transform,
    logical_viewport_size: Vec2,
    saved_interstellar_pose: InterstellarCameraSnapshot,
    marker: &SystemMarkerDerivation,
    catalog_center_du: bevy::math::DVec3,
) -> Option<SystemCameraBridge> {
    let marker_position = (marker.position_du - catalog_center_du).as_vec3();
    SystemCameraBridge::capture(
        camera,
        interstellar_transform,
        logical_viewport_size,
        saved_interstellar_pose,
        marker_position,
        marker.rotation,
        marker.center_body_ids().collect(),
    )
}

impl SystemCameraBridge {
    pub(super) fn capture(
        camera: &Camera,
        interstellar_transform: Transform,
        logical_viewport_size: Vec2,
        saved_interstellar_pose: InterstellarCameraSnapshot,
        marker_position: Vec3,
        marker_rotation: StarfieldRotation,
        represented_center_body_ids: Vec<BodyId>,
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
            represented_center_body_ids,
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
        let represented_center = self
            .represented_center_display_position(presentation)
            .unwrap_or(system_origin);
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
        // The interstellar marker represents the central component(s), which can orbit away
        // from the system origin. Anchor those rendered bodies at the captured marker position
        // first, then hand the camera's aim over to the system origin during the pullback.
        let anchor_position = represented_center.lerp(system_origin, eased_progress);
        let vertical_tangent = (vertical_fov_rad * 0.5).tan();
        let aspect_ratio = logical_viewport_size.x / logical_viewport_size.y;
        let camera_local_anchor = Vec3::new(
            (screen_position.x * 2.0 - 1.0) * depth * vertical_tangent * aspect_ratio,
            (1.0 - screen_position.y * 2.0) * depth * vertical_tangent,
            -depth,
        );
        let camera_position = anchor_position - rotation * camera_local_anchor;
        (camera_position.is_finite() && rotation.is_finite())
            .then_some(Transform::from_translation(camera_position).with_rotation(rotation))
    }

    fn represented_center_display_position(
        &self,
        presentation: &PresentationState,
    ) -> Option<Vec3> {
        let mut center = Vec3::ZERO;
        let mut count = 0;
        for body_id in &self.represented_center_body_ids {
            let Some(index) = presentation
                .bodies
                .iter()
                .position(|body| body.body_id == *body_id)
            else {
                continue;
            };
            let Some(position) = presentation.display_positions.get(index).copied() else {
                continue;
            };
            if !position.is_finite() {
                continue;
            }
            center += position;
            count += 1;
        }
        (count > 0).then_some(center / count as f32)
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
