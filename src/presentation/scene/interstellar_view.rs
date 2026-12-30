use crate::{presentation::actions::PresentationViewMode, universe::SystemId};
use bevy::{camera::visibility::RenderLayers, prelude::*};

mod camera;
mod marker_catalog;
mod marker_render;
mod picking;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use camera::INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION;
use camera::InterstellarCamera;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use camera::InterstellarCameraSnapshot;
pub(super) use marker_catalog::{InterstellarMarkerMaterialCache, synchronize_marker_catalog};
pub(in crate::presentation) use marker_catalog::{SystemMarker, SystemMarkerDerivation};
pub(in crate::presentation) use picking::pick_system_marker;

pub(super) const SYSTEM_WORLD_RENDER_LAYER: usize = 0;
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
    selected_system_id: Option<SystemId>,
    marker_records: Vec<SystemMarkerDerivation>,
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
        self.mode = mode;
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

    pub(in crate::presentation::scene) fn selected_marker_position_relative_to_catalog_center(
        &self,
    ) -> Option<Vec3> {
        let selected = self.selected_system_id?;
        self.marker_records
            .iter()
            .find(|marker| marker.system_id == selected)
            .map(|marker| (marker.position_du - self.catalog_center_du).as_vec3())
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn marker_records(&self) -> &[SystemMarkerDerivation] {
        &self.marker_records
    }

    pub(super) fn select_system(&mut self, system_id: SystemId) -> bool {
        if self.mode != PresentationViewMode::Interstellar
            || !self
                .marker_records
                .iter()
                .any(|marker| marker.system_id == system_id)
        {
            return false;
        }
        self.selected_system_id = Some(system_id);
        true
    }

    pub(super) fn clear_system_selection(&mut self) {
        self.selected_system_id = None;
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
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        fov_rad: f32,
    ) {
        self.camera.orbit(
            delta_physical_px,
            viewport_physical_px,
            self.extent_du,
            fov_rad,
        );
    }

    pub(super) fn pan_camera(
        &mut self,
        delta_physical_px: Vec2,
        viewport_physical_px: Vec2,
        fov_rad: f32,
    ) {
        self.camera.pan(
            delta_physical_px,
            viewport_physical_px,
            self.extent_du,
            fov_rad,
        );
    }

    pub(super) fn zoom_camera(&mut self, wheel_steps: f32, fov_rad: f32, aspect_ratio: f32) {
        self.camera
            .zoom(wheel_steps, self.extent_du, fov_rad, aspect_ratio);
    }

    pub(super) fn reset_camera(&mut self) {
        self.camera.reset();
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn camera_snapshot(&self) -> Option<InterstellarCameraSnapshot> {
        self.camera.snapshot()
    }
}
