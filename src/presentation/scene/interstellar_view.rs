use super::state::{PreparedSystemHandoff, PresentationState};
use crate::{
    presentation::actions::PresentationViewMode,
    universe::{BodyId, SystemId},
};
use bevy::{camera::visibility::RenderLayers, prelude::*};

mod camera;
mod camera_bridge;
mod locked_indicator;
mod marker_catalog;
mod marker_render;
mod picking;
mod starfield_transition;
mod system_lock;
mod transition_control;
mod transition_reveal;
use camera::InterstellarCamera;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use camera::{
    INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION, INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP,
    InterstellarCameraSnapshot,
};
use camera_bridge::SystemCameraBridge;
pub(in crate::presentation::scene) use locked_indicator::spawn_locked_system_indicator;
pub(in crate::presentation::scene) use locked_indicator::update_locked_system_indicator;
pub(super) use marker_catalog::{InterstellarMarkerMaterialCache, synchronize_marker_catalog};
pub(in crate::presentation) use marker_catalog::{SystemMarker, SystemMarkerDerivation};
pub(super) use marker_render::update_marker_pulsar_beams;
pub(in crate::presentation) use picking::pick_system_marker;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use system_lock::{
    INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND, INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
    INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES,
    INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS, INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU,
    INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND, InterstellarTransitionDriver,
};
pub(in crate::presentation) use system_lock::{
    InterstellarSoftAcquisition, InterstellarSystemLock, SystemSelectionSource,
};

pub(super) fn system_display_units_per_interstellar_du(
    presentation: &PresentationState,
) -> Option<f32> {
    camera_bridge::system_display_units_per_interstellar_du(presentation)
}
pub(in crate::presentation::scene) use transition_control::advance_interstellar_transition;
pub(in crate::presentation::scene) use transition_reveal::apply_system_content_reveal;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use transition_reveal::{
    ACCRETION_DISK_REVEAL_DURATION, ACCRETION_DISK_REVEAL_START, MINOR_MOON_EXTENT_SPAN,
    MINOR_MOON_REVEAL_DURATION, MINOR_MOON_REVEAL_START, ORBIT_INDICATOR_REVEAL_DELAY,
    ORBIT_INDICATOR_REVEAL_DURATION, ORBITING_BODY_EXTENT_SPAN, ORBITING_BODY_REVEAL_DURATION,
    ORBITING_BODY_REVEAL_START, SECONDARY_CENTER_EXTENT_SPAN, SECONDARY_CENTER_REVEAL_DURATION,
    SECONDARY_CENTER_REVEAL_START,
};

pub(super) const SYSTEM_WORLD_RENDER_LAYER: usize = 0;
/// World-anchored annotations drawn after effects with body-proxy depth.
pub(super) const SYSTEM_OCCLUDED_ANNOTATION_RENDER_LAYER: usize = 5;
/// Invisible body meshes that supply depth to the post-lensing annotation camera.
pub(super) const SYSTEM_OCCLUSION_PROXY_RENDER_LAYER: usize = 6;
pub(super) const INTERSTELLAR_RENDER_LAYER: usize = 2;
pub(super) const INTERSTELLAR_OVERLAY_RENDER_LAYER: usize = 3;
/// Beam extension on each pole in local central-object body-radius units.
pub(in crate::presentation) const INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII: f32 = 18.0;
/// Dimensionless scale from seeded profile phase-delay periods to the interstellar material.
pub(in crate::presentation) const INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE: f64 = 0.10;
/// Dimensionless scale from seeded profile beam irregularity to the interstellar material.
pub(in crate::presentation) const INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE: f32 = 0.20;

pub(super) fn background_render_layers() -> RenderLayers {
    RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER).with(INTERSTELLAR_RENDER_LAYER)
}

#[derive(Resource, Default)]
pub(in crate::presentation) struct InterstellarViewState {
    pub(super) mode: PresentationViewMode,
    catalog_initialized: bool,
    pub(super) catalog_center_du: bevy::math::DVec3,
    extent_du: f64,
    camera: InterstellarCamera,
    system_camera_bridge: Option<SystemCameraBridge>,
    system_camera_bridge_active: bool,
    selected_system_id: Option<SystemId>,
    selected_system_source: Option<SystemSelectionSource>,
    system_lock: Option<InterstellarSystemLock>,
    soft_acquisition: Option<InterstellarSoftAcquisition>,
    prepared_system_handoff: Option<PreparedSystemHandoff>,
    prepared_selection_for: Option<SystemId>,
    prepared_selection_before: Option<(Option<SystemId>, Option<SystemSelectionSource>)>,
    marker_records: Vec<SystemMarkerDerivation>,
    starfield_transition: Option<starfield_transition::StarfieldCameraPath>,
    #[cfg(feature = "dev-control")]
    marker_performance: InterstellarMarkerPerformance,
}

/// Development telemetry for marker synchronization and pointer picking, in milliseconds.
#[cfg(feature = "dev-control")]
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::presentation) struct InterstellarMarkerPerformance {
    pub(in crate::presentation) catalog_prepare_ms: Option<f64>,
    pub(in crate::presentation) proxy_command_build_ms: Option<f64>,
    pub(in crate::presentation) marker_proxy_count: usize,
    pub(in crate::presentation) unique_material_count: usize,
    pub(in crate::presentation) last_pick_test_ms: Option<f64>,
    pub(in crate::presentation) maximum_pick_test_ms: Option<f64>,
    pub(in crate::presentation) pick_sample_count: u64,
}

impl InterstellarViewState {
    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn marker_performance(
        &self,
    ) -> InterstellarMarkerPerformance {
        self.marker_performance
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn record_catalog_performance(
        &mut self,
        catalog_prepare_ms: f64,
        proxy_command_build_ms: f64,
        marker_proxy_count: usize,
        unique_material_count: usize,
    ) {
        self.marker_performance.catalog_prepare_ms = Some(catalog_prepare_ms);
        self.marker_performance.proxy_command_build_ms = Some(proxy_command_build_ms);
        self.marker_performance.marker_proxy_count = marker_proxy_count;
        self.marker_performance.unique_material_count = unique_material_count;
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn record_pick_test(&mut self, elapsed_ms: f64) {
        self.marker_performance.last_pick_test_ms = Some(elapsed_ms);
        self.marker_performance.maximum_pick_test_ms = Some(
            self.marker_performance
                .maximum_pick_test_ms
                .unwrap_or_default()
                .max(elapsed_ms),
        );
        self.marker_performance.pick_sample_count += 1;
    }

    pub(super) fn set_mode(&mut self, mode: PresentationViewMode) {
        if mode == PresentationViewMode::Interstellar {
            self.restore_saved_interstellar_camera();
            self.system_camera_bridge = None;
            self.system_camera_bridge_active = false;
        }
        self.mode = mode;
        if mode == PresentationViewMode::System {
            self.system_camera_bridge_active = self.system_lock.is_some_and(|lock| {
                lock.approach_progress > 0.0 && self.system_camera_bridge.is_some()
            });
        }
        if mode == PresentationViewMode::System && self.system_lock.is_none() {
            self.soft_acquisition = None;
        }
    }

    pub(super) const fn is_interstellar(&self) -> bool {
        matches!(self.mode, PresentationViewMode::Interstellar)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn mode(&self) -> PresentationViewMode {
        self.mode
    }

    pub(in crate::presentation) const fn selected_system_id(&self) -> Option<SystemId> {
        self.selected_system_id
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn selected_system_source(
        &self,
    ) -> Option<SystemSelectionSource> {
        self.selected_system_source
    }

    pub(in crate::presentation) const fn system_lock(&self) -> Option<InterstellarSystemLock> {
        self.system_lock
    }

    pub(super) fn source_blend_progress(&self) -> Option<f32> {
        if self.mode != PresentationViewMode::System || !self.system_camera_bridge_active {
            return None;
        }
        self.system_lock
            .filter(|lock| lock.approach_progress < 1.0)
            .map(|lock| lock.approach_progress)
    }

    pub(super) fn source_camera_view(
        &mut self,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> Option<(Transform, f32)> {
        let source_transform = self.source_interstellar_transform()?;
        let (_, far_plane) = self
            .camera
            .transform(self.extent_du, vertical_fov_rad, aspect_ratio);
        Some((source_transform, far_plane))
    }

    pub(super) fn source_interstellar_transform(&self) -> Option<Transform> {
        self.source_blend_progress()?;
        self.system_camera_bridge
            .as_ref()
            .map(SystemCameraBridge::saved_interstellar_transform)
    }

    pub(super) fn prepared_system_handoff(
        &self,
        system_id: SystemId,
    ) -> Option<&PreparedSystemHandoff> {
        self.prepared_system_handoff
            .as_ref()
            .filter(|handoff| handoff.system_id == system_id)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn is_system_handoff_prepared(&self, system_id: SystemId) -> bool {
        self.prepared_system_handoff(system_id).is_some()
    }

    pub(super) fn cache_prepared_system_handoff(&mut self, handoff: PreparedSystemHandoff) -> bool {
        let Some(lock) = self
            .system_lock
            .filter(|lock| lock.system_id == handoff.system_id)
        else {
            return false;
        };
        self.prepared_selection_for = Some(lock.system_id);
        self.prepared_selection_before =
            Some((self.selected_system_id, self.selected_system_source));
        if lock.source == SystemSelectionSource::Automatic {
            self.selected_system_id = Some(lock.system_id);
            self.selected_system_source = Some(SystemSelectionSource::Automatic);
        }
        self.prepared_system_handoff = Some(handoff);
        true
    }

    pub(super) fn take_prepared_system_handoff(
        &mut self,
        system_id: SystemId,
    ) -> Option<PreparedSystemHandoff> {
        if self.prepared_system_handoff(system_id).is_some() {
            self.prepared_system_handoff.take()
        } else {
            None
        }
    }

    pub(super) fn complete_prepared_system_handoff(
        &mut self,
        system_id: SystemId,
        progressive: bool,
    ) {
        if self.prepared_selection_for == Some(system_id) {
            self.prepared_system_handoff = None;
            self.prepared_selection_for = None;
            self.prepared_selection_before = None;
        }
        self.soft_acquisition = None;
        if !progressive
            && let Some(lock) = &mut self.system_lock
            && lock.system_id == system_id
        {
            lock.approach_progress = 1.0;
            lock.animated_target_progress = None;
            lock.driver = None;
        }
        self.set_mode(PresentationViewMode::System);
        if progressive && self.system_camera_bridge.is_some() {
            self.system_camera_bridge_active = true;
        }
    }

    pub(super) fn rollback_prepared_system_handoff(&mut self, system_id: SystemId) {
        self.soft_acquisition = None;
        if let Some(lock) = &mut self.system_lock
            && lock.system_id == system_id
        {
            lock.driver = None;
        }
        if self.prepared_selection_for != Some(system_id) {
            return;
        }
        if let Some((selected_system_id, selected_system_source)) = self.prepared_selection_before {
            self.selected_system_id = selected_system_id;
            self.selected_system_source = selected_system_source;
        }
        self.prepared_system_handoff = None;
        self.prepared_selection_for = None;
        self.prepared_selection_before = None;
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) const fn soft_acquisition(
        &self,
    ) -> Option<InterstellarSoftAcquisition> {
        self.soft_acquisition
    }

    pub(in crate::presentation::scene) fn marker_position_relative_to_catalog_center(
        &self,
        system_id: SystemId,
    ) -> Option<Vec3> {
        self.marker_record(system_id)
            .map(|marker| (marker.position_du - self.catalog_center_du).as_vec3())
    }

    pub(super) fn marker_record(&self, system_id: SystemId) -> Option<&SystemMarkerDerivation> {
        self.marker_records
            .iter()
            .find(|marker| marker.system_id == system_id)
    }

    pub(in crate::presentation::scene) fn locked_marker_component_radius(
        &self,
        body_id: BodyId,
    ) -> Option<f32> {
        let system_id = self.system_lock?.system_id;
        let marker = self.marker_record(system_id)?;
        let component = match &marker.composition {
            crate::presentation::scene::appearance::SystemCenterMarkerComposition::Single(
                component,
            )
            | crate::presentation::scene::appearance::SystemCenterMarkerComposition::DominantRepresentative(
                component,
            ) => component,
            crate::presentation::scene::appearance::SystemCenterMarkerComposition::Compressed(
                components,
            ) => components.iter().find(|component| component.body_id == body_id)?,
        };
        if component.body_id != body_id {
            return None;
        }
        super::interstellar_placement::marker_radius_display_units(
            component.radius_fraction_of_envelope,
        )
        .map(|radius| radius as f32)
    }

    pub(in crate::presentation::scene) fn selected_marker_position_relative_to_catalog_center(
        &self,
    ) -> Option<Vec3> {
        self.selected_system_id
            .and_then(|system_id| self.marker_position_relative_to_catalog_center(system_id))
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn marker_records(&self) -> &[SystemMarkerDerivation] {
        &self.marker_records
    }

    pub(super) fn camera_transform(
        &mut self,
        vertical_fov_rad: f32,
        aspect_ratio: f32,
    ) -> (Transform, f32) {
        self.camera
            .transform(self.extent_du, vertical_fov_rad, aspect_ratio)
    }

    pub(super) fn orbit_camera(
        &mut self,
        camera: &Camera,
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        logical_viewport_size: Vec2,
        fov_rad: f32,
    ) {
        self.soft_acquisition = None;
        self.clear_system_camera_bridge();
        self.camera.orbit(
            delta_physical_px,
            viewport_physical_px,
            self.extent_du,
            fov_rad,
        );
        self.refresh_locked_camera_bridge(camera, logical_viewport_size, fov_rad);
    }

    pub(super) fn pan_camera(
        &mut self,
        camera: &Camera,
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        logical_viewport_size: Vec2,
        fov_rad: f32,
    ) {
        self.soft_acquisition = None;
        self.clear_system_camera_bridge();
        self.camera.pan(
            delta_physical_px,
            viewport_physical_px,
            self.extent_du,
            fov_rad,
        );
        self.refresh_locked_camera_bridge(camera, logical_viewport_size, fov_rad);
    }

    pub(super) fn reset_camera(&mut self) {
        self.camera.reset();
        self.clear_system_camera_bridge();
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn camera_snapshot(&self) -> Option<InterstellarCameraSnapshot> {
        self.camera.snapshot()
    }

    pub(super) fn capture_system_camera_bridge(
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
        let marker_position = (marker.position_du - self.catalog_center_du).as_vec3();
        let Some(bridge) = SystemCameraBridge::capture(
            camera,
            interstellar_transform,
            logical_viewport_size,
            snapshot,
            marker_position,
            marker.rotation,
        ) else {
            return false;
        };
        self.system_camera_bridge = Some(bridge);
        true
    }

    fn refresh_locked_camera_bridge(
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

    pub(super) fn system_camera_bridge_transform(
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

    pub(super) const fn system_camera_bridge_active(&self) -> bool {
        self.system_camera_bridge_active
    }

    pub(super) fn restore_saved_interstellar_camera(&mut self) -> bool {
        let Some(bridge) = self.system_camera_bridge.as_ref() else {
            return false;
        };
        self.camera.restore(bridge.saved_interstellar_pose());
        true
    }

    pub(super) fn clear_system_camera_bridge(&mut self) {
        self.system_camera_bridge = None;
        self.system_camera_bridge_active = false;
    }
}
