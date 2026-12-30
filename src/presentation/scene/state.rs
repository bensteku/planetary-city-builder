use super::super::actions::GameAction;
use super::appearance::{
    AccretionDiskMaterial, AccretionDiskVisualProfile, NeutronStarPulsarProfile,
    PulsarBeamMaterial, RingDisplayMaterial, SolarMappedMaterial, StarAtmosphereMaterial,
    StarSurfaceMaterial, SurfaceAppearance,
};
use super::geometry::{MinorBodyInteractionEnvelope, SPHERE_LOD_LEVEL_COUNT};
use super::ring_wake_diagnostics::RingWakeDiagnostics;
use super::starfield_view::StarfieldViewConfig;
use super::unresolved_visibility::UnresolvedMarkerEvaluationStatus;
use crate::universe::{
    BodyId, BodyKind, GeneratedSystem, GlobalUniverse, OrbitalFrameId, SystemId,
};
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Component)]
pub(in crate::presentation) struct SystemCamera;

#[derive(Component, Default)]
pub(in crate::presentation::scene) struct SelectionIndicator {
    pub(in crate::presentation::scene) visible_handle: Handle<GizmoAsset>,
    pub(in crate::presentation::scene) hidden_handle: Handle<GizmoAsset>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::presentation) enum UiOverlayMode {
    AllIndicators,
    #[default]
    WithoutMinorMoonOrbits,
    Hidden,
}

impl UiOverlayMode {
    pub(in crate::presentation) fn as_str(self) -> &'static str {
        match self {
            Self::AllIndicators => "all_indicators",
            Self::WithoutMinorMoonOrbits => "without_minor_moon_orbits",
            Self::Hidden => "hidden",
        }
    }

    pub(in crate::presentation) fn shows_selection_indicator(self) -> bool {
        self != Self::Hidden
    }

    pub(in crate::presentation) fn shows_orbit_indicators(self) -> bool {
        self != Self::Hidden
    }

    pub(in crate::presentation) fn shows_minor_moon_orbits(self) -> bool {
        self == Self::AllIndicators
    }
}

#[derive(Resource, Default)]
pub(in crate::presentation) struct UiOverlayState {
    pub(in crate::presentation) mode: UiOverlayMode,
}

impl UiOverlayState {
    pub(in crate::presentation) fn cycle(&mut self) -> UiOverlayMode {
        self.mode = match self.mode {
            UiOverlayMode::AllIndicators => UiOverlayMode::WithoutMinorMoonOrbits,
            UiOverlayMode::WithoutMinorMoonOrbits => UiOverlayMode::Hidden,
            UiOverlayMode::Hidden => UiOverlayMode::AllIndicators,
        };
        self.mode
    }
}

#[derive(Component)]
pub(in crate::presentation::scene) struct RenderProxy {
    pub(in crate::presentation::scene) body_id: BodyId,
    pub(in crate::presentation::scene) mesh_lod_index: usize,
}

#[derive(Component)]
pub(in crate::presentation::scene) struct RingProxy {
    pub(in crate::presentation::scene) body_id: BodyId,
}

#[derive(Component)]
pub(in crate::presentation::scene) struct StarLight {
    pub(in crate::presentation::scene) body_id: BodyId,
}

#[derive(Component)]
pub(in crate::presentation::scene) struct PulsarBeamProxy {
    pub(in crate::presentation::scene) body_id: BodyId,
}

#[derive(Component)]
pub(in crate::presentation::scene) struct AccretionDiskProxy {
    pub(in crate::presentation::scene) body_id: BodyId,
}

#[derive(Clone, Resource)]
pub(in crate::presentation::scene) struct SharedSphereMeshes {
    pub(in crate::presentation::scene) levels: [Handle<Mesh>; SPHERE_LOD_LEVEL_COUNT],
    pub(in crate::presentation::scene) atmosphere_strand_topology: Handle<Mesh>,
    pub(in crate::presentation::scene) atmosphere_filament_topology: Handle<Mesh>,
    pub(in crate::presentation::scene) atmosphere_streamer_topology: Handle<Mesh>,
    pub(in crate::presentation::scene) pulsar_beam_topology: Handle<Mesh>,
    pub(in crate::presentation::scene) accretion_disk_topology: Handle<Mesh>,
}

#[derive(Resource, Default)]
pub(in crate::presentation::scene) struct PendingSystemReplacement(
    pub(in crate::presentation::scene) Option<PendingReplacement>,
);

pub(in crate::presentation::scene) struct PendingReplacement {
    pub(in crate::presentation::scene) system: GeneratedSystem,
    pub(in crate::presentation::scene) action: GameAction,
    pub(in crate::presentation::scene) global_universe: Option<GlobalUniverse>,
    pub(in crate::presentation::scene) starfield_view_config: Option<StarfieldViewConfig>,
    pub(in crate::presentation::scene) progressive_system_handoff: bool,
    #[cfg(feature = "dev-control")]
    pub(in crate::presentation::scene) request_id: Option<String>,
}

pub(in crate::presentation::scene) struct PreparedSystemHandoff {
    pub(in crate::presentation::scene) system_id: SystemId,
    pub(in crate::presentation::scene) scene: PreparedSystemScene,
}

pub(in crate::presentation::scene) enum PreparedSystemScene {
    AlreadyActive {
        starfield_view_config: StarfieldViewConfig,
    },
    Replacement {
        system: GeneratedSystem,
        starfield_view_config: StarfieldViewConfig,
    },
}

#[derive(Resource, Default)]
pub(in crate::presentation) struct RegenerationDiagnostics {
    pub(in crate::presentation) generation_ms: Option<f64>,
    pub(in crate::presentation) replacement_ms: Option<f64>,
    pub(in crate::presentation) previous_body_count: usize,
    pub(in crate::presentation) current_body_count: usize,
    pub(in crate::presentation) previous_frame_count: usize,
    pub(in crate::presentation) current_frame_count: usize,
    pub(in crate::presentation) reclaimed_material_count: usize,
}

pub(in crate::presentation::scene) type PrimaryWindowSingle<'w, 's> =
    Single<'w, 's, &'static Window, With<PrimaryWindow>>;
pub(in crate::presentation::scene) type SceneCameraSingle<'w, 's> = Single<
    'w,
    's,
    (
        &'static Camera,
        &'static GlobalTransform,
        &'static Projection,
    ),
    With<SystemCamera>,
>;
pub(in crate::presentation::scene) type MutableSceneCamera<'w, 's> = Single<
    'w,
    's,
    (
        &'static Camera,
        &'static mut Transform,
        &'static mut Projection,
    ),
    (With<SystemCamera>, Without<SelectionIndicator>),
>;
pub(in crate::presentation::scene) type MutableSelectionIndicator<'w, 's> = Single<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Visibility,
        &'static mut Gizmo,
        &'static SelectionIndicator,
    ),
    (With<SelectionIndicator>, Without<SystemCamera>),
>;
pub(in crate::presentation::scene) type MutableBodyRenderProxies<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut RenderProxy,
        &'static mut Transform,
        &'static mut Mesh3d,
        &'static mut Visibility,
    ),
    (Without<Gizmo>, Without<StarLight>),
>;

#[derive(Clone)]
pub(in crate::presentation) struct PresentationBody {
    pub(in crate::presentation) body_id: BodyId,
    pub(in crate::presentation) kind: BodyKind,
    pub(in crate::presentation) presentation_radius: f32,
    /// Rendered apoapsis offset from this body's immediate parent.
    pub(in crate::presentation::scene) local_orbit_bound: f32,
    /// Dimensionless multiplier on this body's already-mapped display-space orbit offset.
    pub(in crate::presentation) local_orbit_display_scale: f32,
    /// Dimensionless presentation-layout clearance multiplier for this body's orbit offset.
    pub(in crate::presentation) orbit_clearance_scale: f32,
    /// Display-space distance / physical distance in display units; convert meter offsets by dividing by METERS_PER_DISPLAY_UNIT first.
    pub(in crate::presentation) presentation_orbit_scale_factor: f64,
    pub(in crate::presentation) domain_entity: Entity,
    pub(in crate::presentation) proxy_entity: Entity,
    pub(in crate::presentation) parent_index: Option<usize>,
    pub(in crate::presentation) parent_frame_index: Option<usize>,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) appearance: SurfaceAppearance,
    pub(in crate::presentation) interaction_envelope: Option<MinorBodyInteractionEnvelope>,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) lighting_gain: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) stellar_illumination_visibility: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) projected_diameter_px: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) reflected_pixel_flux_estimate: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) conservative_upper_bound_pixel_flux_estimate: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) unresolved_marker_evaluation_status:
        UnresolvedMarkerEvaluationStatus,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) detailed_star_evaluations: u8,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) stellar_point_cue_weight: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) stellar_point_cue_linear_intensity: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) stellar_camera_visibility: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) stellar_mesh_emission_weight: f32,
    pub(in crate::presentation) unresolved_marker_alpha: f32,
    pub(in crate::presentation::scene) material: Option<Handle<SolarMappedMaterial>>,
    pub(in crate::presentation::scene) star_surface_material: Option<Handle<StarSurfaceMaterial>>,
    pub(in crate::presentation) neutron_star_pulsar_profile: Option<NeutronStarPulsarProfile>,
    pub(in crate::presentation::scene) pulsar_beam: Option<PulsarBeamPresentation>,
    pub(in crate::presentation::scene) accretion_disk: Option<AccretionDiskPresentation>,
    pub(in crate::presentation) star_atmosphere: Option<StarAtmospherePresentation>,
}

impl PresentationBody {
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) fn accretion_disk_outer_radius_display_units(&self) -> Option<f32> {
        self.accretion_disk
            .as_ref()
            .map(|disk| disk.outer_radius_display_units)
    }
}

#[derive(Clone)]
pub(in crate::presentation::scene) struct PulsarBeamPresentation {
    pub(in crate::presentation::scene) proxy_entity: Entity,
    pub(in crate::presentation::scene) material: Handle<PulsarBeamMaterial>,
}

#[derive(Clone)]
pub(in crate::presentation::scene) struct AccretionDiskPresentation {
    pub(in crate::presentation::scene) proxy_entity: Entity,
    pub(in crate::presentation::scene) material: Handle<AccretionDiskMaterial>,
    pub(in crate::presentation::scene) profile: AccretionDiskVisualProfile,
    /// Scale-aware visible outer radius, refreshed with system positions each frame.
    pub(in crate::presentation::scene) outer_radius_display_units: f32,
}

#[derive(Clone)]
pub(in crate::presentation) struct StarAtmospherePresentation {
    pub(in crate::presentation::scene) strand_material: Handle<StarAtmosphereMaterial>,
    pub(in crate::presentation::scene) chromosphere_material: Handle<StarAtmosphereMaterial>,
    pub(in crate::presentation::scene) filament_material: Handle<StarAtmosphereMaterial>,
    pub(in crate::presentation::scene) corona_material: Handle<StarAtmosphereMaterial>,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) prominence_loop_count: usize,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) jet_strand_count: usize,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) filament_strand_count: usize,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) streamer_fan_count: usize,
}
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct RingPresentationTelemetry {
    pub(in crate::presentation) display_inner_radius: f32,
    pub(in crate::presentation) display_outer_radius: f32,
    pub(in crate::presentation) lod_weights: [f32; 3],
    pub(in crate::presentation) projected_width_px: f32,
    pub(in crate::presentation) projected_grain_size_px: f32,
    pub(in crate::presentation) close_detail_weight: f32,
    pub(in crate::presentation) close_particle_size_px: f32,
    pub(in crate::presentation) close_patch_distance_display: f32,
    pub(in crate::presentation) detail_tier_weights: [f32; 5],
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) detail_tier_size_px: [f32; 5],
    pub(in crate::presentation) parent_particle_weight: f32,
    pub(in crate::presentation) child_particle_weight: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) parent_particle_size_px: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) child_particle_size_px: f32,
    pub(in crate::presentation) procedural_particle_layer_active: bool,
    pub(in crate::presentation) view_plane_cosine: f32,
    pub(in crate::presentation) stellar_plane_incidence: f32,
    pub(in crate::presentation) shadow_source_count: u8,
    pub(in crate::presentation) ringshine_gain: f32,
    pub(in crate::presentation) motion_detail_visibility: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) differential_phase_span_rad: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) differential_shear_cells_per_pixel: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) phase_table_quality: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) screen_motion_visibility: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) differential_motion_weight: f32,
    pub(in crate::presentation) phase_inner_rad: f32,
    pub(in crate::presentation) phase_middle_rad: f32,
    pub(in crate::presentation) phase_outer_rad: f32,
    pub(in crate::presentation) moon_wakes: Vec<RingWakeDiagnostics>,
}

#[derive(Clone)]
pub(in crate::presentation) struct PresentationRing {
    pub(in crate::presentation) body_id: BodyId,
    pub(in crate::presentation::scene) body_index: usize,
    pub(in crate::presentation::scene) domain_entity: Entity,
    pub(in crate::presentation::scene) proxy_entity: Entity,
    pub(in crate::presentation::scene) wake_body_indices: Vec<usize>,
    pub(in crate::presentation::scene) material: Handle<RingDisplayMaterial>,
    pub(in crate::presentation) telemetry: RingPresentationTelemetry,
}

#[derive(Clone)]
pub(in crate::presentation) struct PresentationFrame {
    pub(in crate::presentation) id: OrbitalFrameId,
    pub(in crate::presentation) domain_entity: Entity,
    pub(in crate::presentation::scene) parent_frame_index: Option<usize>,
    /// Dimensionless presentation-layout clearance multiplier for this frame's orbit offset.
    pub(in crate::presentation) orbit_clearance_scale: f32,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::presentation::scene) enum LayoutNode {
    Body(usize),
    Frame(usize),
}

#[derive(Clone, Copy, Debug)]
pub(in crate::presentation::scene) struct LayoutChild {
    pub(in crate::presentation::scene) parent: LayoutNode,
    pub(in crate::presentation::scene) node: LayoutNode,
    pub(in crate::presentation::scene) semi_major_axis_m: f64,
}

#[derive(Resource, Default)]
pub(in crate::presentation) struct PresentationState {
    pub(in crate::presentation) bodies: Vec<PresentationBody>,
    pub(in crate::presentation) rings: Vec<PresentationRing>,
    pub(in crate::presentation) frames: Vec<PresentationFrame>,
    /// Render-local mapped positions in display units (`f32`), relative to `render_frame.origin_display`.
    pub(in crate::presentation) display_positions: Vec<Vec3>,
    /// Hierarchically composed mapped system-scene positions in display units (`f64`).
    pub(in crate::presentation) system_display_positions: Vec<DVec3>,
    pub(in crate::presentation) display_radii: Vec<f32>,
    /// Evaluated positions relative to the system barycentre, in physical metres (`f64`).
    pub(in crate::presentation) physical_positions_m: Vec<DVec3>,
    /// Orbital-frame mapped positions in the same display frame and units as `display_positions`.
    pub(in crate::presentation) frame_display_positions: Vec<Vec3>,
    /// Hierarchically composed mapped system-scene frame positions in display units (`f64`).
    pub(in crate::presentation) frame_system_display_positions: Vec<DVec3>,
    /// Evaluated orbital-frame positions relative to the system barycentre, in physical metres (`f64`).
    pub(in crate::presentation) frame_physical_positions_m: Vec<DVec3>,
    pub(in crate::presentation::scene) frame_orbit_bounds: Vec<f32>,
    /// Cumulative root-relative extent through each body's surface and generated ring.
    pub(in crate::presentation::scene) orbit_bounds: Vec<f32>,
    /// Reused scratch storage for bottom-up presentation layout clearance.
    pub(in crate::presentation::scene) layout_children: Vec<LayoutChild>,
    pub(in crate::presentation::scene) body_layout_extents: Vec<f32>,
    pub(in crate::presentation::scene) frame_layout_extents: Vec<f32>,
    /// Scale-dependent key for the derived orbit-clearance layout.
    pub(in crate::presentation::scene) orbit_clearance_layout_key:
        Option<(crate::presentation::ScaleMode, u32)>,
    pub(in crate::presentation) system_pan_radius: f32,
    pub(in crate::presentation) render_frame: RenderFrameState,
    pub(in crate::presentation) minor_body_closeup: Option<MinorBodyCloseup>,
}

impl PresentationState {
    pub(in crate::presentation::scene) fn invalidate_orbit_clearance_layout(&mut self) {
        self.orbit_clearance_layout_key = None;
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::presentation) struct RenderFrameState {
    /// System-barycentre-relative physical origin in metres (`f64`).
    pub(in crate::presentation) origin_physical_m: DVec3,
    /// System-scene display origin (`f64`), subtracted before render-local narrowing.
    pub(in crate::presentation) origin_display: DVec3,
    /// Physical positions directly define rendered positions in the active scale blend.
    pub(in crate::presentation) physical_mapping_active: bool,
    /// Camera transform expressed in the same render-local display frame as positions.
    pub(in crate::presentation) camera_local_transform: Transform,
}

impl Default for RenderFrameState {
    fn default() -> Self {
        Self {
            origin_physical_m: DVec3::ZERO,
            origin_display: DVec3::ZERO,
            physical_mapping_active: false,
            camera_local_transform: Transform::IDENTITY,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(in crate::presentation) struct MinorBodyCloseup {
    pub(in crate::presentation) body_id: BodyId,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) host_id: BodyId,
}
