use bevy::{math::DVec3, prelude::*};

mod soft_acquisition;

use super::marker_catalog::SystemMarkerDerivation;
use crate::presentation::{actions::PresentationViewMode, navigation::CameraPose};
use crate::universe::SystemId;
pub(in crate::presentation) use soft_acquisition::InterstellarSoftAcquisition;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use soft_acquisition::{
    INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
    INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES,
    INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS,
    INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND,
};

/// Camera-to-target distance in interstellar display units (`DU`) that begins system locking.
pub(in crate::presentation) const INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU: f64 = 12.0;
const MAX_PENDING_APPROACH_WHEEL_STEPS: f32 = 1_000.0;
/// Dimensionless normalized approach progress consumed by one wheel step.
pub(in crate::presentation) const INTERSTELLAR_APPROACH_PROGRESS_PER_WHEEL_STEP: f32 = 0.18;
/// Normalized approach progress traversed per presentation-time second by animated travel and queued wheel input.
pub(in crate::presentation) const INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND: f32 = 0.3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::presentation) enum SystemSelectionSource {
    Manual,
    Automatic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(in crate::presentation) enum InterstellarTransitionDriver {
    Wheel,
    AnimatedAction,
}

impl InterstellarTransitionDriver {
    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn as_str(self) -> &'static str {
        match self {
            Self::Wheel => "wheel",
            Self::AnimatedAction => "animated_action",
        }
    }
}

impl SystemSelectionSource {
    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Automatic => "automatic",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct InterstellarSystemLock {
    pub(in crate::presentation) system_id: SystemId,
    pub(in crate::presentation) source: SystemSelectionSource,
    pub(in crate::presentation) center_distance_viewport_heights: Option<f32>,
    pub(in crate::presentation) approach_progress: f32,
    pub(in crate::presentation) pending_wheel_steps: f32,
    pub(in crate::presentation) driver: Option<InterstellarTransitionDriver>,
    pub(in crate::presentation) animated_target_progress: Option<f32>,
    pub(in crate::presentation) system_overview_pose: Option<CameraPose>,
    pub(in crate::presentation) last_progress_direction: Option<i8>,
}

impl InterstellarSystemLock {
    fn new(
        system_id: SystemId,
        source: SystemSelectionSource,
        center_distance_viewport_heights: Option<f32>,
    ) -> Self {
        Self {
            system_id,
            source,
            center_distance_viewport_heights,
            approach_progress: 0.0,
            pending_wheel_steps: 0.0,
            driver: None,
            animated_target_progress: None,
            system_overview_pose: None,
            last_progress_direction: None,
        }
    }

    pub(super) fn queue_wheel_steps(&mut self, wheel_steps: f32) {
        self.pending_wheel_steps = (self.pending_wheel_steps + wheel_steps).clamp(
            -MAX_PENDING_APPROACH_WHEEL_STEPS,
            MAX_PENDING_APPROACH_WHEEL_STEPS,
        );
        self.driver = Some(InterstellarTransitionDriver::Wheel);
        self.animated_target_progress = None;
        if wheel_steps != 0.0 {
            self.last_progress_direction = Some(if wheel_steps > 0.0 { 1 } else { -1 });
        }
    }

    pub(in crate::presentation) fn marker_opacity(self) -> f32 {
        (1.0 - self.approach_progress).clamp(0.0, 1.0)
    }
}

impl super::InterstellarViewState {
    pub(in crate::presentation::scene) fn select_system(&mut self, system_id: SystemId) -> bool {
        if self.mode != PresentationViewMode::Interstellar
            || self.system_lock.is_some()
            || !self
                .marker_records
                .iter()
                .any(|marker| marker.system_id == system_id)
        {
            return false;
        }
        self.selected_system_id = Some(system_id);
        self.selected_system_source = Some(SystemSelectionSource::Manual);
        if let Some(acquisition) = &mut self.soft_acquisition {
            acquisition.system_id = system_id;
            acquisition.source = SystemSelectionSource::Manual;
            acquisition.center_distance_viewport_heights = None;
        }
        true
    }

    pub(in crate::presentation::scene) fn clear_system_selection(&mut self) -> bool {
        if self.system_lock.is_some() {
            return false;
        }
        self.selected_system_id = None;
        self.selected_system_source = None;
        self.soft_acquisition = None;
        true
    }

    pub(in crate::presentation::scene) fn zoom_camera(
        &mut self,
        wheel_steps: f32,
        camera: &Camera,
        viewport_size: Vec2,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) {
        if wheel_steps == 0.0 {
            return;
        }
        if let Some(lock) = &mut self.system_lock {
            if wheel_steps > 0.0 {
                lock.queue_wheel_steps(wheel_steps);
                return;
            }
            if lock.approach_progress > 0.0 {
                lock.queue_wheel_steps(wheel_steps);
                return;
            }
            self.system_lock = None;
            self.prepared_system_handoff = None;
            self.prepared_selection_for = None;
            self.prepared_selection_before = None;
            self.clear_system_camera_bridge();
            self.camera
                .zoom(wheel_steps, self.extent_du, vertical_fov_rad, aspect_ratio);
            return;
        }

        if wheel_steps < 0.0
            && self
                .soft_acquisition
                .is_some_and(|acquisition| !acquisition.has_entered_acquisition_band)
        {
            self.soft_acquisition = None;
        }

        self.acquire_soft_target(
            wheel_steps,
            camera,
            viewport_size,
            vertical_fov_rad,
            aspect_ratio,
        );

        let Some(residual_steps) = self.camera.zoom_to_system_lock(
            wheel_steps,
            self.extent_du,
            vertical_fov_rad,
            aspect_ratio,
            INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU,
        ) else {
            return;
        };
        let (transform, _) = self
            .camera
            .transform(self.extent_du, vertical_fov_rad, aspect_ratio);
        let camera_transform = GlobalTransform::from(transform);
        let Some(lock) = resolve_system_lock(
            camera,
            &camera_transform,
            viewport_size,
            self.catalog_center_du,
            &self.marker_records,
            self.selected_system_id.zip(self.selected_system_source),
            self.soft_acquisition,
        ) else {
            return;
        };
        self.capture_system_camera_bridge(camera, transform, viewport_size, lock.system_id);
        if self.soft_acquisition.is_none() {
            let origin_camera_target_du =
                self.camera
                    .current_target_du(self.extent_du, vertical_fov_rad, aspect_ratio);
            let camera_distance_du =
                self.camera
                    .current_distance_du(self.extent_du, vertical_fov_rad, aspect_ratio);
            self.soft_acquisition = Some(InterstellarSoftAcquisition::new(
                lock.system_id,
                lock.source,
                lock.center_distance_viewport_heights,
                origin_camera_target_du,
                camera_distance_du,
            ));
        }
        self.system_lock = Some(lock);
        if residual_steps > 0.0 {
            self.system_lock
                .as_mut()
                .expect("new system lock is present")
                .queue_wheel_steps(residual_steps);
        }
    }

    pub(in crate::presentation::scene) fn handle_marker_catalog_rebuild(
        &mut self,
        markers: &[SystemMarkerDerivation],
    ) {
        // A catalog rebuild changes marker positions and invalidates transient camera targeting.
        self.soft_acquisition = None;
        self.prepared_system_handoff = None;
        self.prepared_selection_for = None;
        self.prepared_selection_before = None;
        self.system_lock = None;
        let has_marker = |system_id| markers.iter().any(|marker| marker.system_id == system_id);
        if self
            .selected_system_id
            .is_some_and(|system_id| !has_marker(system_id))
        {
            self.selected_system_id = None;
            self.selected_system_source = None;
        }
    }
}

pub(super) fn resolve_system_lock(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_size: Vec2,
    catalog_center_du: DVec3,
    marker_records: &[SystemMarkerDerivation],
    selected_system: Option<(SystemId, SystemSelectionSource)>,
    soft_acquisition: Option<InterstellarSoftAcquisition>,
) -> Option<InterstellarSystemLock> {
    if viewport_size.y <= 0.0 || !viewport_size.y.is_finite() {
        return None;
    }

    if let Some((selected_id, SystemSelectionSource::Manual)) = selected_system {
        let marker = marker_records
            .iter()
            .find(|marker| marker.system_id == selected_id)?;
        return Some(InterstellarSystemLock::new(
            selected_id,
            SystemSelectionSource::Manual,
            projected_center_distance(
                camera,
                camera_transform,
                viewport_size,
                marker.position_du - catalog_center_du,
            ),
        ));
    }

    if let Some(acquisition) = soft_acquisition
        && marker_records
            .iter()
            .any(|marker| marker.system_id == acquisition.system_id)
    {
        return Some(InterstellarSystemLock::new(
            acquisition.system_id,
            acquisition.source,
            acquisition.center_distance_viewport_heights,
        ));
    }

    nearest_projected_system(
        camera,
        camera_transform,
        viewport_size,
        catalog_center_du,
        marker_records,
    )
    .map(|(system_id, distance)| {
        InterstellarSystemLock::new(system_id, SystemSelectionSource::Automatic, Some(distance))
    })
}

fn nearest_projected_system(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_size: Vec2,
    catalog_center_du: DVec3,
    marker_records: &[SystemMarkerDerivation],
) -> Option<(SystemId, f32)> {
    marker_records
        .iter()
        .filter_map(|marker| {
            let distance = projected_center_distance(
                camera,
                camera_transform,
                viewport_size,
                marker.position_du - catalog_center_du,
            )?;
            Some((distance, marker.system_id))
        })
        .min_by(|first, second| {
            first
                .0
                .total_cmp(&second.0)
                .then_with(|| first.1.cmp(&second.1))
        })
        .map(|(distance, system_id)| (system_id, distance))
}

fn projected_center_distance(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_size: Vec2,
    marker_position_relative_to_catalog_center: DVec3,
) -> Option<f32> {
    let projected = camera
        .world_to_viewport(
            camera_transform,
            marker_position_relative_to_catalog_center.as_vec3(),
        )
        .ok()?;
    if !projected.x.is_finite() || !projected.y.is_finite() {
        return None;
    }
    Some(projected.distance(viewport_size * 0.5) / viewport_size.y)
}
