use bevy::{math::DVec3, prelude::*};

use super::super::InterstellarViewState;
use super::{
    INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU, SystemSelectionSource, nearest_projected_system,
    projected_center_distance,
};
use crate::universe::SystemId;

/// Camera-to-target distance in interstellar display units (`DU`) where distance-based soft aim is full.
pub(in crate::presentation) const INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU: f64 = 96.0;
/// Dimensionless screen-space radius, measured in viewport heights, for automatic acquisition.
pub(in crate::presentation) const INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS: f32 =
    0.25;
/// Exponential soft-aim response in inverse presentation seconds.
pub(in crate::presentation) const INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND: f32 = 1.0;
/// Maximum number of zoom-path projection poses tested per wheel action.
pub(in crate::presentation) const INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES: usize = 8;
/// Dimensionless log ratio between adjacent camera distances when sampling a zoom path.
const SOFT_ACQUISITION_SAMPLE_LOG_DISTANCE: f64 = 0.36;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct InterstellarSoftAcquisition {
    pub(in crate::presentation) system_id: SystemId,
    pub(in crate::presentation) source: SystemSelectionSource,
    pub(in crate::presentation) center_distance_viewport_heights: Option<f32>,
    pub(in crate::presentation) aim_progress: f32,
    pub(in crate::presentation) aim_goal_progress: f32,
    pub(in crate::presentation) has_entered_acquisition_band: bool,
    last_camera_distance_du: f64,
    origin_camera_target_du: DVec3,
}

impl InterstellarSoftAcquisition {
    pub(super) fn new(
        system_id: SystemId,
        source: SystemSelectionSource,
        center_distance_viewport_heights: Option<f32>,
        origin_camera_target_du: DVec3,
        camera_distance_du: f64,
    ) -> Self {
        Self {
            system_id,
            source,
            center_distance_viewport_heights,
            aim_progress: 0.0,
            aim_goal_progress: 0.0,
            has_entered_acquisition_band: camera_distance_du
                <= INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
            last_camera_distance_du: camera_distance_du,
            origin_camera_target_du,
        }
    }
}

impl InterstellarViewState {
    pub(in crate::presentation::scene) fn update_soft_acquisition_aim(
        &mut self,
        camera: &Camera,
        viewport_size: Vec2,
        delta_seconds: f32,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) {
        if !self.is_interstellar() {
            return;
        }
        if self
            .system_lock()
            .is_some_and(|lock| lock.approach_progress > 0.0)
        {
            self.soft_acquisition = None;
            return;
        }
        let Some(mut acquisition) = self.soft_acquisition else {
            return;
        };
        let distance_du =
            self.camera
                .current_distance_du(self.extent_du, vertical_fov_rad, aspect_ratio);
        acquisition.has_entered_acquisition_band |=
            distance_du <= INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU;
        let distance_goal = soft_aim_progress_for_distance(distance_du);
        let Some(marker_position_du) = self
            .marker_records
            .iter()
            .find(|marker| marker.system_id == acquisition.system_id)
            .map(|marker| marker.position_du - self.catalog_center_du)
        else {
            self.soft_acquisition = None;
            return;
        };
        let (camera_transform, _) =
            self.camera
                .transform(self.extent_du, vertical_fov_rad, aspect_ratio);
        let global_camera_transform = GlobalTransform::from(camera_transform);
        let screen_goal = projected_center_distance(
            camera,
            &global_camera_transform,
            viewport_size,
            marker_position_du,
        )
        .map_or(1.0, |distance| {
            (distance / INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS).clamp(0.0, 1.0)
        });
        if distance_du <= acquisition.last_camera_distance_du {
            acquisition.aim_goal_progress = acquisition
                .aim_goal_progress
                .max(distance_goal)
                .max(screen_goal);
        } else {
            acquisition.aim_goal_progress = distance_goal;
        }
        acquisition.last_camera_distance_du = distance_du;
        let response = 1.0
            - (-INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND * delta_seconds.max(0.0)).exp();
        acquisition.aim_progress +=
            (acquisition.aim_goal_progress - acquisition.aim_progress) * response;
        let camera_target_du = acquisition
            .origin_camera_target_du
            .lerp(marker_position_du, f64::from(acquisition.aim_progress));
        self.camera.set_target_du(camera_target_du);
        if self.system_lock.is_none()
            && distance_du > INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU
            && acquisition.has_entered_acquisition_band
            && acquisition.aim_progress <= 0.001
        {
            self.camera
                .set_target_du(acquisition.origin_camera_target_du);
            self.soft_acquisition = None;
        } else {
            self.soft_acquisition = Some(acquisition);
        }
        self.refresh_locked_camera_bridge(camera, viewport_size, vertical_fov_rad);
    }

    pub(super) fn acquire_soft_target(
        &mut self,
        wheel_steps: f32,
        camera: &Camera,
        viewport_size: Vec2,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) {
        if wheel_steps <= 0.0 {
            return;
        }
        if let Some((system_id, SystemSelectionSource::Manual)) =
            self.selected_system_id.zip(self.selected_system_source)
        {
            if let Some(acquisition) = &mut self.soft_acquisition {
                acquisition.system_id = system_id;
                acquisition.source = SystemSelectionSource::Manual;
                acquisition.center_distance_viewport_heights = None;
            } else {
                let origin_camera_target_du =
                    self.camera
                        .current_target_du(self.extent_du, vertical_fov_rad, aspect_ratio);
                let camera_distance_du =
                    self.camera
                        .current_distance_du(self.extent_du, vertical_fov_rad, aspect_ratio);
                self.soft_acquisition = Some(InterstellarSoftAcquisition::new(
                    system_id,
                    SystemSelectionSource::Manual,
                    None,
                    origin_camera_target_du,
                    camera_distance_du,
                ));
            }
            return;
        }
        if self.soft_acquisition.is_some() || viewport_size.y <= 0.0 || !viewport_size.y.is_finite()
        {
            return;
        }

        let current_distance_du =
            self.camera
                .current_distance_du(self.extent_du, vertical_fov_rad, aspect_ratio);
        let requested_distance_du = self.camera.distance_after_zoom(
            wheel_steps,
            self.extent_du,
            vertical_fov_rad,
            aspect_ratio,
        );
        let preview_end_distance_du = requested_distance_du
            .max(INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU)
            .min(current_distance_du);
        let start_target_du =
            self.camera
                .current_target_du(self.extent_du, vertical_fov_rad, aspect_ratio);
        let log_distance_span = (current_distance_du / preview_end_distance_du).ln();
        let sample_count = if log_distance_span > f64::EPSILON {
            ((log_distance_span / SOFT_ACQUISITION_SAMPLE_LOG_DISTANCE).ceil() as usize + 1)
                .clamp(3, INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES)
        } else {
            1
        };
        let mut nearest = None;
        for sample_index in 0..sample_count {
            let progress = sample_index as f64 / sample_count.saturating_sub(1).max(1) as f64;
            let sample_distance_du = current_distance_du
                * (preview_end_distance_du / current_distance_du).powf(progress);
            let transform = self.camera.transform_at_distance(
                sample_distance_du,
                self.extent_du,
                vertical_fov_rad,
                aspect_ratio,
            );
            let global_transform = GlobalTransform::from(transform);
            if let Some(candidate) = nearest_projected_system(
                camera,
                &global_transform,
                viewport_size,
                self.catalog_center_du,
                &self.marker_records,
            ) && candidate.1 <= INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS
                && nearest.is_none_or(|current: (SystemId, f32)| {
                    candidate.1.total_cmp(&current.1).is_lt()
                        || (candidate.1.total_cmp(&current.1).is_eq() && candidate.0 < current.0)
                })
            {
                nearest = Some(candidate);
            }
        }
        let Some((system_id, center_distance_viewport_heights)) = nearest else {
            return;
        };
        self.soft_acquisition = Some(InterstellarSoftAcquisition::new(
            system_id,
            SystemSelectionSource::Automatic,
            Some(center_distance_viewport_heights),
            start_target_du,
            current_distance_du,
        ));
    }
}

fn soft_aim_progress_for_distance(distance_du: f64) -> f32 {
    ((INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU - distance_du)
        / (INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU - INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU))
        .clamp(0.0, 1.0) as f32
}
