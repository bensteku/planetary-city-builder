mod accretion_disk;
mod brown_dwarf;
mod brown_dwarf_color;
mod central_object;
mod cloud_wind;
mod gas_giant;
mod gas_palette;
mod jet_phase;
mod lighting;
mod minor_moon_palette;
mod pulsar;
mod pulsar_beam;
mod ring_material;
mod seed;
mod star;
mod star_activity;
mod star_atmosphere;
mod star_corona;
mod star_jets;
mod star_profile;
mod star_spots;
mod star_surface;
mod stellar_shadow;
mod storm_motion;
mod surface;
mod surface_features;
mod surface_palette;

pub(in crate::presentation) use accretion_disk::AccretionDiskVisualProfile;
pub(in crate::presentation::scene) use accretion_disk::{
    AccretionDiskMaterial, accretion_disk_material, update_accretion_disk_material,
};
pub(in crate::presentation::scene) use brown_dwarf_color::brown_dwarf_spectrum_color_srgb;
pub(in crate::presentation) use central_object::CentralObjectPresentationInput;
pub(in crate::presentation::scene) use central_object::presentation_illumination_luminosity_w;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use central_object::{
    NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K,
    NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K,
};
pub(in crate::presentation) use central_object::{
    SystemCenterMarkerComponent, SystemCenterMarkerComposition, central_object_marker_inputs,
    central_object_presentation_input, compose_system_center_marker,
};
pub(in crate::presentation) use cloud_wind::CloudWindSpeedMultiplier;
pub(in crate::presentation) use cloud_wind::{
    GAS_FINE_CLOUD_ADVECTION_FACTOR, GAS_FINE_CLOUD_TURNOVER_RATE, GAS_TEMPORAL_FILTER_STRENGTH,
};
pub(in crate::presentation) use jet_phase::{JetPhaseUniforms, evaluate_jet_phases};
pub(in crate::presentation::scene) use lighting::{
    DEFAULT_AMBIENT_BRIGHTNESS, DEFAULT_AMBIENT_COLOR_SRGB, STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS,
    SolarMappedLighting, SolarMappedMaterial, SolarMappedUniform, body_material_for_kind,
    presentation_illumination_gain, solar_luminous_power_lm,
};
pub(in crate::presentation) use pulsar::NeutronStarPulsarProfile;
pub(in crate::presentation::scene) use pulsar::maximum_planetary_inclination_rad;
pub(in crate::presentation::scene) use pulsar_beam::{
    PulsarBeamMaterial, pulsar_beam_material, update_pulsar_beam_material,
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
    StarAtmosphereMaterial, star_atmosphere_material, star_chromosphere_material,
    star_filament_material, star_large_scale_corona_material, update_star_atmosphere_material,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use star_corona::star_corona_state;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use star_corona::{
    STAR_CORONA_VISIBLE_STRENGTH_THRESHOLD, STAR_CORONAL_HOLE_CAPACITY,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use star_jets::star_jet_states;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use star_spots::{
    STAR_SITE_VISIBLE_STRENGTH_THRESHOLD, STAR_SPOT_GROUP_COUNT, STAR_SPOT_SITE_TIME_MULTIPLIER,
    active_star_site_count, star_spot_states, sunspot_region_weight,
};
pub(in crate::presentation::scene) use star_surface::{
    StarSurfaceMaterial, StarSurfaceUniform, neutron_star_surface_material, star_surface_material,
    white_dwarf_star_surface_material,
};
pub(in crate::presentation::scene) use stellar_shadow::{
    MAX_RING_SHADOWS_PER_STAR, MAX_SPHERE_SHADOWS_PER_STAR, StellarRingShadowUniform,
    StellarShadowUniform,
};
pub(in crate::presentation) use storm_motion::{StormMotionUniforms, evaluate_storm_motion};
pub(in crate::presentation::scene) use surface::{SurfaceAppearance, surface_appearance};
