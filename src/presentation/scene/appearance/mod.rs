mod cloud_wind;
mod gas_giant;
mod gas_palette;
mod jet_phase;
mod lighting;
mod minor_moon_palette;
mod ring_material;
mod seed;
mod star;
mod star_atmosphere;
mod star_surface;
mod storm_motion;
mod surface;
mod surface_features;
mod surface_palette;

pub(in crate::presentation) use cloud_wind::CloudWindSpeedMultiplier;
pub(in crate::presentation) use cloud_wind::{
    GAS_FINE_CLOUD_ADVECTION_FACTOR, GAS_FINE_CLOUD_TURNOVER_RATE, GAS_TEMPORAL_FILTER_STRENGTH,
};
pub(in crate::presentation) use jet_phase::{JetPhaseUniforms, evaluate_jet_phases};
pub(in crate::presentation::scene) use lighting::{
    DEFAULT_AMBIENT_BRIGHTNESS, DEFAULT_AMBIENT_COLOR_SRGB, ParentShadowUniform,
    SolarMappedLighting, SolarMappedMaterial, SolarMappedUniform, body_material_for_kind,
    presentation_illumination_gain, solar_luminous_power_lm,
};
pub(in crate::presentation::scene) use ring_material::RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS;
pub(in crate::presentation) use ring_material::RING_MOON_WAKE_SHADER_SLOTS;
pub(in crate::presentation::scene) use ring_material::{
    RING_GRAIN_SPACING_SCALE, RING_PARTICLE_DIAMETER_SCALE, RING_PHASE_SAMPLE_COUNT,
    RingDisplayMaterial, RingDisplayUniform, RingLightingUniform, RingMaterialExtension,
    RingMoonWakeUniform,
};
pub(in crate::presentation) use star::{StarPresentationInput, star_presentation_input};
pub(in crate::presentation::scene) use star_atmosphere::{
    StarAtmosphereMaterial, star_atmosphere_material, update_star_atmosphere_material,
};
pub(in crate::presentation::scene) use star_surface::{
    StarSurfaceMaterial, StarSurfaceUniform, star_surface_material,
};
pub(in crate::presentation) use storm_motion::{StormMotionUniforms, evaluate_storm_motion};
pub(in crate::presentation::scene) use surface::{SurfaceAppearance, surface_appearance};
