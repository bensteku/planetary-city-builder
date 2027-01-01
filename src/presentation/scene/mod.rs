mod accretion_disk_extent;
mod accretion_disk_setup;
mod accretion_disk_update;
mod action_application;
mod action_execution;
mod adaptive_layout;
mod andromeda;
mod apparent_extent;
mod appearance;
mod black_hole_lensing;
mod body_edit;
mod body_positions;
mod camera_aim;
mod central_object_render;
mod colonies;
mod doppler_shift;
mod focused_major_moon_positions;
mod frame_edit;
mod frame_positions;
mod geometry;
mod gizmo_overlay;
mod habitability_invalidation;
mod habitability_overlay;
mod input;
mod interstellar_placement;
mod interstellar_view;
mod milky_way;
mod minor_body_regeneration;
mod navigation;
mod nebulae;
mod orbit_visuals;
mod other_galaxies;
mod physical_record_edits;
mod position_update;
mod presentation_layout;
mod proxy_update;
mod pulsar_beam_update;
mod regeneration;
mod ring_aware_orbits;
mod ring_lighting;
mod ring_motion;
mod ring_visuals;
mod ring_wake_debug_startup;
mod ring_wake_diagnostics;
mod ring_wake_field;
mod ring_wakes;
mod rockets;
mod screen_space_cues;
mod setup;
mod star_clusters;
mod starfield_dust;
mod starfield_exposure;
mod starfield_layers;
mod starfield_view;
mod state;
mod stellar_eclipse;
mod stellar_shadow;
mod stellar_visual_scale;
mod system_generation;
mod system_handoff;
mod system_presentation;
#[cfg(test)]
mod tests;
mod transition_blend;
mod unresolved_visibility;
mod world_occlusion;

/// Normalized fixture radius where extended pale starfield emission begins its edge fade.
const STARFIELD_FIXTURE_EDGE_FADE_START: f32 = 0.48;

pub use starfield_view::{
    StarfieldPresentationSettings, StarfieldViewConfig, StarfieldViewConfigError,
};

use crate::presentation::{DisplayScale, actions::ActionQueue, navigation::NavigationState};
use crate::universe::SandboxClock;
use appearance::{
    DEFAULT_AMBIENT_BRIGHTNESS, DEFAULT_AMBIENT_COLOR_SRGB, SolarMappedMaterial,
    StarAtmosphereMaterial, StarSurfaceMaterial,
};
use bevy::prelude::*;
use state::PendingSystemReplacement;
use stellar_shadow::StellarShadowIndex;

pub(super) use appearance::CloudWindSpeedMultiplier;
#[cfg(feature = "dev-control")]
pub(super) use appearance::NeutronStarPulsarProfile;
#[cfg(feature = "dev-control")]
pub(super) use appearance::RING_MOON_WAKE_SHADER_SLOTS;
#[cfg(feature = "dev-control")]
pub(super) use appearance::StarPresentationInput;
#[cfg(feature = "dev-control")]
pub(super) use appearance::central_object_presentation_input;
#[cfg(feature = "dev-control")]
pub(super) use appearance::star_presentation_input;
#[cfg(feature = "dev-control")]
pub(super) use appearance::{AccretionDiskVisualProfile, CentralObjectPresentationInput};
#[cfg(feature = "dev-control")]
pub(super) use appearance::{
    NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K,
    NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K,
};
#[cfg(feature = "dev-control")]
pub(super) use appearance::{
    STAR_CORONA_VISIBLE_STRENGTH_THRESHOLD, STAR_CORONAL_HOLE_CAPACITY,
    STAR_SITE_VISIBLE_STRENGTH_THRESHOLD, STAR_SPOT_GROUP_COUNT, STAR_SPOT_SITE_TIME_MULTIPLIER,
    active_star_site_count, star_corona_state, star_jet_states, star_spot_states,
    sunspot_region_weight,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use appearance::{
    SystemCenterMarkerComponent, SystemCenterMarkerComposition,
};
#[cfg(feature = "dev-control")]
#[cfg(feature = "dev-control")]
pub(super) use appearance::{evaluate_jet_phases, evaluate_storm_motion};
#[cfg(feature = "dev-control")]
pub(super) use body_positions::ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR;
#[cfg(feature = "dev-control")]
pub(super) use doppler_shift::DopplerShiftTelemetry;
#[cfg(feature = "dev-control")]
pub(super) use geometry::STAR_STREAMER_FAN_COUNT;
#[cfg(feature = "dev-control")]
pub(super) use geometry::{MINOR_BODY_LOD_LEVEL_COUNT, MINOR_BODY_SHAPE_TUNING};
pub(super) use geometry::{MINOR_BODY_SHAPE_GENERATOR_VERSION, MinorBodyShapeMeshCache};
#[cfg(feature = "dev-control")]
pub(super) use geometry::{STAR_FILAMENT_COUNT, STAR_FILAMENT_SITE_INDICES};
#[cfg(feature = "dev-control")]
pub(super) use geometry::{STAR_JET_COUNT, STAR_PROMINENCE_LOOP_COUNT};
#[cfg(feature = "dev-control")]
pub(super) use geometry::{
    minor_body_shape_axis_scales, minor_body_shape_feature_axis_body_local,
    minor_body_shape_morphology,
};
pub(in crate::presentation) use habitability_overlay::HabitabilityOverlayState;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use interstellar_placement::{
    DISTANCE_COMPRESSION_REFERENCE_DISTANCE_M, INTERSTELLAR_DISPLAY_UNITS_AT_REFERENCE_DISTANCE,
    INTERSTELLAR_DISTANCE_PRESENTATION_SCALE, MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS,
    SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use interstellar_view::{
    ACCRETION_DISK_REVEAL_DURATION, ACCRETION_DISK_REVEAL_START,
    INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND, INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP,
    INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
    INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES,
    INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS, INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU,
    INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND, InterstellarTransitionDriver,
    MINOR_MOON_EXTENT_SPAN, MINOR_MOON_REVEAL_DURATION, MINOR_MOON_REVEAL_START,
    ORBIT_INDICATOR_REVEAL_DELAY, ORBIT_INDICATOR_REVEAL_DURATION, ORBITING_BODY_EXTENT_SPAN,
    ORBITING_BODY_REVEAL_DURATION, ORBITING_BODY_REVEAL_START, SECONDARY_CENTER_EXTENT_SPAN,
    SECONDARY_CENTER_REVEAL_DURATION, SECONDARY_CENTER_REVEAL_START, SystemMarkerDerivation,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use interstellar_view::{
    INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION, INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE,
    INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII, INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE,
    pick_system_marker,
};
pub(in crate::presentation) use interstellar_view::{InterstellarViewState, SystemMarker};
pub(super) use ring_motion::RingMotionClock;
#[cfg(feature = "dev-control")]
pub(super) use ring_motion::{
    RING_TIME_RATE_BLEND_END_MULTIPLIER, RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND,
    ring_effective_time_rate, ring_presentation_time_multiplier,
};
#[cfg(feature = "dev-control")]
pub(super) use ring_wake_diagnostics::RingWakeDiagnostics;
#[cfg(feature = "dev-control")]
pub(super) use ring_wake_field::{
    HILL_EXTENSION_MULTIPLIER, MAX_HILL_EXTENSION_RING_WIDTH_FRACTION,
    MAX_WAKE_REFILL_FLOW_SCALE_RADII, MAX_WAKE_REFILL_RING_WIDTH_FRACTION,
    MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION, WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII,
    WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII, WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION,
    WAKE_CROSS_TRACK_SUPPORT_WIDTHS, WAKE_DENSITY_ENVELOPE_RADII, WAKE_EXPANSION_RECOVERY_RADII,
    WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER, WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
    WAKE_FLOW_MAP_STRENGTH, WAKE_FLOW_RADIAL_PUSH_GAIN, WAKE_FLOW_RECOVERY_RADII,
    WAKE_FLOW_RESPONSE_FRACTION, WAKE_HEAD_SHOULDER_DENSITY_GAIN, WAKE_HEAD_SHOULDER_WIDTH_RADII,
    WAKE_LEADING_CLEARANCE_HILL_FRACTION, WAKE_MAP_INVERSE_ITERATIONS,
    WAKE_MAX_FLOW_EXPANSION_STRENGTH, WAKE_MAX_FLOW_SHEAR_STRENGTH, WAKE_MAX_SITE_DENSITY,
    WAKE_MIN_SPEED_RESPONSE_FACTOR, WAKE_MOON_CONTACT_CLEARANCE_FACTOR,
    WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII, WAKE_MOON_CONTACT_LEADING_RECOVERY_RADII,
    WAKE_MOON_CONTACT_TRAILING_RECOVERY_RADII, WAKE_RECOVERY_START_FRACTION,
    WAKE_REFILL_TIME_ORBITS, WAKE_RESPONSE_ORBITS, WAKE_SHEAR_SIGMA_RECOVERY_FRACTION,
    WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION, WAKE_TEAR_TAPER_EXPONENT,
    WAKE_TEAR_TRAILING_SHOULDER_GAIN, WAKE_TRAILING_CLEARANCE_HILL_FRACTION,
    WAKE_WING_HALF_WIDTH_HILL_RADII, WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION,
    WAKE_WING_ROOT_WIDTH_FRACTION, WAKE_WING_SITE_DENSITY_GAIN,
    WAKE_WING_WIDTH_GROWTH_END_PROGRESS,
};
#[cfg(feature = "dev-control")]
pub(super) use ring_wakes::{
    COPLANAR_ORBIT_TOLERANCE_RAD, PHYSICAL_SCALE_TOLERANCE,
    RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION, SCALE_MEASUREMENT_ROUNDOFF,
};
#[cfg(feature = "dev-control")]
pub(super) use screen_space_cues::{STAR_POINT_CUE_DIAMETER_PX, STAR_POINT_FADE_END_DIAMETER_PX};
#[cfg(feature = "dev-control")]
pub(super) use starfield_exposure::StarfieldExposureState;
pub(in crate::presentation) use state::PresentationState;
pub(super) use state::RegenerationDiagnostics;
#[cfg(feature = "dev-control")]
pub(super) use state::RingPresentationTelemetry;
pub(in crate::presentation) use state::SystemCamera;
pub(in crate::presentation) use state::{UiOverlayMode, UiOverlayState};
#[cfg(feature = "dev-control")]
pub(super) use stellar_eclipse::STAR_POINT_FADE_START_DIAMETER_PX;
#[cfg(feature = "dev-control")]
pub(super) use unresolved_visibility::{
    FULL_MARKER_BODY_DIAMETER_PX, FULL_MARKER_PIXEL_FLUX, MAX_UNRESOLVED_BODY_DIAMETER_PX,
    MIN_MARKER_PIXEL_FLUX, UNRESOLVED_MARKER_DIAMETER_PX,
};

#[derive(Default)]
pub struct SystemScenePlugin {
    debug_ring_plane_moon_startup: bool,
    starfield_view: Option<starfield_view::StarfieldViewConfig>,
}

impl SystemScenePlugin {
    pub fn with_debug_ring_plane_moon_startup(mut self) -> Self {
        self.debug_ring_plane_moon_startup = true;
        self
    }

    pub fn with_starfield_view(
        mut self,
        starfield_view: starfield_view::StarfieldViewConfig,
    ) -> Self {
        self.starfield_view = Some(starfield_view);
        self
    }
}

impl Plugin for SystemScenePlugin {
    fn build(&self, app: &mut App) {
        if let Some(starfield_view) = &self.starfield_view {
            app.insert_resource(starfield_view.clone());
        }
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(
                DEFAULT_AMBIENT_COLOR_SRGB[0],
                DEFAULT_AMBIENT_COLOR_SRGB[1],
                DEFAULT_AMBIENT_COLOR_SRGB[2],
            ),
            brightness: DEFAULT_AMBIENT_BRIGHTNESS,
            ..default()
        })
        .init_resource::<SandboxClock>()
        .init_resource::<RingMotionClock>()
        .init_resource::<CloudWindSpeedMultiplier>()
        .init_resource::<DisplayScale>()
        .init_resource::<NavigationState>()
        .init_resource::<ActionQueue>()
        .init_resource::<PresentationState>()
        .init_resource::<interstellar_view::InterstellarViewState>()
        .init_resource::<interstellar_view::InterstellarMarkerMaterialCache>()
        .init_resource::<UiOverlayState>()
        .init_resource::<crate::universe::ColonyNetworkState>()
        .init_resource::<super::ui::UiPalette>()
        .init_resource::<super::ui::UiChromeState>()
        .init_resource::<super::ui::UiPointerCapture>()
        .init_resource::<super::ui::NameIndicatorState>()
        .init_resource::<habitability_overlay::HabitabilityOverlayState>()
        .init_resource::<MinorBodyShapeMeshCache>()
        .init_resource::<StellarShadowIndex>()
        .init_resource::<PendingSystemReplacement>()
        .init_resource::<RegenerationDiagnostics>()
        .init_resource::<screen_space_cues::DistantCueInputs>()
        .init_resource::<starfield_exposure::StarfieldExposureState>()
        .add_plugins(MaterialPlugin::<SolarMappedMaterial>::default())
        .add_plugins(MaterialPlugin::<StarSurfaceMaterial>::default())
        .add_plugins(MaterialPlugin::<StarAtmosphereMaterial>::default())
        .add_plugins(MaterialPlugin::<appearance::PulsarBeamMaterial>::default())
        .add_plugins(MaterialPlugin::<appearance::AccretionDiskMaterial>::default())
        .add_plugins(MaterialPlugin::<world_occlusion::WorldOcclusionMaterial>::default())
        .add_plugins(black_hole_lensing::BlackHoleLensingPlugin)
        .add_plugins(doppler_shift::DopplerShiftPlugin)
        .add_plugins(gizmo_overlay::SystemGizmoOverlayPlugin)
        .add_plugins(MaterialPlugin::<
            habitability_overlay::HabitabilityOverlayMaterial,
        >::default())
        .add_plugins(MaterialPlugin::<appearance::RingDisplayMaterial>::default())
        .add_plugins(UiMaterialPlugin::<super::ui::PanelSurfaceMaterial>::default())
        .add_systems(Startup, setup::spawn_system_scene)
        .add_systems(Startup, super::ui::spawn_ui_root)
        .add_systems(
            Update,
            (
                input::advance_sandbox_clock,
                ring_motion::synchronize_ring_motion_clock,
                super::ui::handle_ui_interactions,
                input::process_navigation_input,
                action_execution::process_game_actions,
                regeneration::apply_pending_regeneration,
                interstellar_view::synchronize_marker_catalog,
                position_update::update_scene_positions,
                colonies::advance_colony_network,
                stellar_shadow::rebuild_stellar_shadow_index,
                navigation::advance_navigation_state,
                interstellar_view::advance_interstellar_transition,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                super::ui::update_hud,
                super::ui::update_navigator_drawer,
                super::ui::update_inspector_panel,
            )
                .after(action_execution::process_game_actions)
                .after(navigation::advance_navigation_state),
        )
        .add_systems(
            Update,
            (
                proxy_update::update_body_proxies,
                world_occlusion::synchronize_world_occlusion_proxies,
                pulsar_beam_update::update_pulsar_beams,
                interstellar_view::update_marker_pulsar_beams,
                navigation::update_navigation_camera,
                orbit_visuals::update_orbit_visuals,
                colonies::synchronize_colony_visuals,
                rockets::synchronize_rocket_visuals,
                transition_blend::update_source_view_blend,
                interstellar_view::update_locked_system_indicator,
                habitability_overlay::update_habitability_overlay,
                ring_visuals::update_ring_proxies,
            )
                .chain()
                .after(interstellar_view::advance_interstellar_transition),
        )
        .add_systems(
            Update,
            accretion_disk_update::update_accretion_disks
                .after(navigation::update_navigation_camera),
        )
        .add_systems(
            Update,
            interstellar_view::apply_system_content_reveal
                .after(ring_visuals::update_ring_proxies)
                .after(accretion_disk_update::update_accretion_disks),
        )
        .add_systems(
            PostUpdate,
            (
                interstellar_view::update_marker_accretion_disks,
                starfield_view::update_distant_starfield_candidates,
                starfield_exposure::update_starfield_exposure_system,
                screen_space_cues::update_screen_space_cues,
                starfield_exposure::apply_background_exposure,
            )
                .chain()
                .after(TransformSystems::Propagate),
        );

        app.add_systems(
            PostUpdate,
            super::ui::update_name_indicators
                .after(TransformSystems::Propagate)
                .before(bevy::ui::UiSystems::Layout),
        );

        if self.starfield_view.is_some() {
            app.add_systems(
                Update,
                (
                    milky_way::update_milky_way_layer_transform,
                    andromeda::update_andromeda_layer_transform,
                    other_galaxies::update_other_galaxy_layer_transforms,
                    nebulae::update_nebula_layer_transforms,
                )
                    .after(navigation::update_navigation_camera),
            );
        }

        if self.debug_ring_plane_moon_startup {
            app.add_systems(
                Startup,
                ring_wake_debug_startup::queue_ring_plane_moon_debug_sequence,
            );
        }
    }
}
