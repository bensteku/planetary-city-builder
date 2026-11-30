mod cloud_wind;
mod gas_giant;
mod gas_palette;
mod lighting;
mod seed;
mod storm_motion;
mod surface;
mod surface_features;
mod surface_palette;

pub(in crate::presentation) use cloud_wind::CloudWindSpeedMultiplier;
pub(in crate::presentation) use cloud_wind::{
    GAS_FINE_CLOUD_ADVECTION_FACTOR, GAS_FINE_CLOUD_TURNOVER_RATE, GAS_TEMPORAL_FILTER_STRENGTH,
    cloud_wind_phase,
};
pub(in crate::presentation::scene) use lighting::{
    DEFAULT_AMBIENT_BRIGHTNESS, DEFAULT_AMBIENT_COLOR_SRGB, SolarMappedLighting,
    SolarMappedMaterial, SolarMappedUniform, body_material_for_kind,
    presentation_illumination_gain, solar_luminous_power_lm,
};
pub(in crate::presentation) use storm_motion::{StormMotionUniforms, evaluate_storm_motion};
pub(in crate::presentation::scene) use surface::{SurfaceAppearance, surface_appearance};
