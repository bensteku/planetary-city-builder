use super::{
    gas_giant::{MAX_GAS_GIANT_BANDS, MAX_GAS_GIANT_STORMS},
    seed::{AppearanceRandom, mix_seed, surface_seed},
    surface_features::{SURFACE_FEATURE_COUNT, SurfaceFeatures, generate_surface_features},
    surface_palette::{SurfacePalette, generate_surface_palette},
};
use crate::universe::{BodyKind, BodyRecord, GasGiantAppearanceSettings};
use bevy::prelude::*;

pub(in crate::presentation::scene) const SURFACE_APPEARANCE_VERSION: u32 = 1;
const GAS_GIANT_APPEARANCE_VERSION: u32 = 1;
const BROWN_DWARF_APPEARANCE_VERSION: u32 = 1;
const SURFACE_APPEARANCE_SEED_DOMAIN_ID: u32 = 3;
const GAS_GIANT_APPEARANCE_SEED_DOMAIN_ID: u32 = 30;
const BROWN_DWARF_APPEARANCE_SEED_DOMAIN_ID: u32 = 1;
const GAS_GIANT_BASE_SEED_DOMAIN_ID: u32 = 19;
const GAS_GIANT_STORM_DYNAMICS_SEED_DOMAIN_ID: u32 = 21;
const GAS_GIANT_STORM_DYNAMICS_SEED_SALT: u64 = 0x6a29_3c87_f054_b1de;

#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct SurfaceAppearance {
    pub(in crate::presentation) version: u32,
    pub(in crate::presentation) seed: u64,
    pub(in crate::presentation) profile: &'static str,
    pub(in crate::presentation) base_color_srgb: [f32; 3],
    pub(in crate::presentation) accent_color_srgb: [f32; 3],
    pub(in crate::presentation) storm_color_srgb: [f32; 3],
    pub(in crate::presentation) storm_colors_srgb: [[f32; 3]; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) storm_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) storm_flow_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) storm_edge_offsets: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) storm_material_seeds: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) has_major_storm: bool,
    pub(in crate::presentation) band_palette_srgb: [[f32; 3]; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation) band_traits: [[f32; 4]; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation) jet_speed_multipliers: [f32; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation) marbled_style: bool,
    pub(in crate::presentation) shader_kind: f32,
    pub(in crate::presentation) band_strength: f32,
    pub(in crate::presentation) crater_strength: f32,
    pub(in crate::presentation) noise_strength: f32,
    pub(in crate::presentation) relief_strength: f32,
    pub(in crate::presentation) crater_count: usize,
    pub(in crate::presentation) storm_count: usize,
    pub(in crate::presentation) irradiation_factor: f32,
    pub(in crate::presentation) band_count: f32,
    pub(in crate::presentation) turbulence_strength: f32,
    pub(in crate::presentation) storm_strength: f32,
    pub(in crate::presentation) cloud_relief_strength: f32,
    pub(in crate::presentation) cloud_wind_speed_m_s: f32,
    pub(in crate::presentation) cloud_wind_shear: f32,
    pub(in crate::presentation) cloud_fine_turnover_multiplier: f32,
    pub(in crate::presentation) brown_dwarf_cloud_sedimentation_efficiency: Option<f32>,
    pub(in crate::presentation) brown_dwarf_log_surface_gravity_cgs: Option<f32>,
    pub(in crate::presentation) brown_dwarf_emission_strength: Option<f32>,
    pub(in crate::presentation::scene) noise_offset: Vec3,
    pub(in crate::presentation) features: [Vec4; SURFACE_FEATURE_COUNT],
}

pub(in crate::presentation::scene) fn surface_appearance(
    system_seed: u64,
    body: &BodyRecord,
    stellar_luminosity_w: f64,
    gas_settings: GasGiantAppearanceSettings,
) -> SurfaceAppearance {
    let version = match body.kind {
        BodyKind::GasGiant => GAS_GIANT_APPEARANCE_VERSION,
        BodyKind::BrownDwarf => BROWN_DWARF_APPEARANCE_VERSION,
        _ => SURFACE_APPEARANCE_VERSION,
    };
    let seed_domain_id = match body.kind {
        BodyKind::GasGiant => GAS_GIANT_APPEARANCE_SEED_DOMAIN_ID,
        BodyKind::BrownDwarf => BROWN_DWARF_APPEARANCE_SEED_DOMAIN_ID,
        _ => SURFACE_APPEARANCE_SEED_DOMAIN_ID,
    };
    let base_seed = surface_seed(system_seed, body.id, seed_domain_id);
    let seed = if body.kind == BodyKind::MinorMoon {
        body.minor_body_shape
            .map(|shape| mix_seed(base_seed ^ shape.seed))
            .unwrap_or(base_seed)
    } else {
        base_seed
    };
    let generation_seed = if body.kind == BodyKind::GasGiant {
        surface_seed(system_seed, body.id, GAS_GIANT_BASE_SEED_DOMAIN_ID)
    } else {
        seed
    };
    let storm_dynamics_seed = if body.kind == BodyKind::GasGiant {
        surface_seed(
            system_seed,
            body.id,
            GAS_GIANT_STORM_DYNAMICS_SEED_DOMAIN_ID,
        )
    } else {
        seed
    };
    let mut storm_dynamics_random = AppearanceRandom(mix_seed(
        storm_dynamics_seed ^ GAS_GIANT_STORM_DYNAMICS_SEED_SALT,
    ));
    let SurfacePalette {
        profile,
        shader_kind,
        palette,
        gas_traits,
        marbled_style,
        brown_dwarf_cloud_sedimentation_efficiency,
        brown_dwarf_log_surface_gravity_cgs,
        brown_dwarf_emission_strength,
        mut random,
    } = generate_surface_palette(
        system_seed,
        body,
        stellar_luminosity_w,
        gas_settings,
        generation_seed,
    );
    let SurfaceFeatures {
        features,
        crater_count,
        storm_count,
        storm_profiles,
        storm_flow_profiles,
        storm_edge_offsets,
        storm_material_seeds,
        relief_strength,
        gas_traits,
    } = generate_surface_features(
        body.kind,
        palette,
        gas_traits,
        gas_settings,
        &mut random,
        &mut storm_dynamics_random,
    );

    SurfaceAppearance {
        version,
        seed,
        profile,
        base_color_srgb: palette.base,
        accent_color_srgb: palette.accent,
        storm_color_srgb: gas_traits.storm_color_srgb,
        storm_colors_srgb: gas_traits.storm_colors_srgb,
        storm_profiles,
        storm_flow_profiles,
        storm_edge_offsets,
        storm_material_seeds,
        has_major_storm: gas_traits.has_major_storm,
        band_palette_srgb: gas_traits.band_palette_srgb,
        band_traits: gas_traits.band_traits,
        jet_speed_multipliers: gas_traits.jet_speed_multipliers,
        marbled_style,
        shader_kind,
        band_strength: palette.bands,
        crater_strength: palette.craters,
        noise_strength: palette.noise,
        relief_strength,
        crater_count,
        storm_count,
        irradiation_factor: gas_traits.irradiation_factor,
        band_count: gas_traits.band_count,
        turbulence_strength: gas_traits.turbulence_strength,
        storm_strength: gas_traits.storm_strength,
        cloud_relief_strength: gas_traits.cloud_relief_strength,
        cloud_wind_speed_m_s: gas_traits.cloud_wind_speed_m_s,
        cloud_wind_shear: gas_traits.cloud_wind_shear,
        cloud_fine_turnover_multiplier: gas_traits.cloud_fine_turnover_multiplier,
        brown_dwarf_cloud_sedimentation_efficiency,
        brown_dwarf_log_surface_gravity_cgs,
        brown_dwarf_emission_strength,
        noise_offset: Vec3::new(
            random.range_f32(-64.0, 64.0),
            random.range_f32(-64.0, 64.0),
            random.range_f32(-64.0, 64.0),
        ),
        features,
    }
}
