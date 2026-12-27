use super::{
    gas_giant::{AppearancePalette, GasGiantTraits, MAX_GAS_GIANT_BANDS, MAX_GAS_GIANT_STORMS},
    gas_palette::gas_white_cloud_bias,
    seed::{AppearanceRandom, mix_seed},
};
use crate::universe::{BodyKind, GasGiantAppearanceSettings};
use bevy::prelude::*;

pub(in crate::presentation::scene::appearance) const SURFACE_FEATURE_COUNT: usize = 32;

#[derive(Clone, Copy)]
pub(super) struct SurfaceFeatures {
    pub(super) features: [Vec4; SURFACE_FEATURE_COUNT],
    pub(super) crater_count: usize,
    pub(super) storm_count: usize,
    pub(super) storm_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(super) storm_flow_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(super) storm_edge_offsets: [Vec4; MAX_GAS_GIANT_STORMS],
    // Per-slot core phase seed, collar phase seed, eddy angle, and radial selector.
    pub(super) storm_material_seeds: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(super) relief_strength: f32,
    pub(super) gas_traits: GasGiantTraits,
}

pub(super) fn generate_surface_features(
    body_kind: BodyKind,
    palette: AppearancePalette,
    gas_traits: Option<GasGiantTraits>,
    gas_settings: GasGiantAppearanceSettings,
    random: &mut AppearanceRandom,
    storm_dynamics_random: &mut AppearanceRandom,
) -> SurfaceFeatures {
    let mut features = [Vec4::ZERO; SURFACE_FEATURE_COUNT];
    let crater_count = if matches!(
        body_kind,
        BodyKind::RockyPlanet | BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
    ) {
        match body_kind {
            BodyKind::RockyPlanet => 24 + (random.next_u64() % 9) as usize,
            BodyKind::RockyMoon => 26 + (random.next_u64() % 7) as usize,
            BodyKind::IcyMoon => 16 + (random.next_u64() % 17) as usize,
            BodyKind::MinorMoon => 24 + (random.next_u64() % 9) as usize,
            _ => 0,
        }
    } else {
        0
    };
    let major_crater_count = match body_kind {
        BodyKind::RockyPlanet => 6,
        BodyKind::RockyMoon => 7,
        BodyKind::IcyMoon => 4,
        BodyKind::MinorMoon => 5,
        _ => 0,
    };
    for (crater_index, crater) in features.iter_mut().take(crater_count).enumerate() {
        let z = random.range_f32(-1.0, 1.0);
        let longitude = random.range_f32(0.0, std::f32::consts::TAU);
        let horizontal = (1.0 - z * z).sqrt();
        let center = Vec3::new(
            horizontal * longitude.cos(),
            horizontal * longitude.sin(),
            z,
        );
        let radius = if body_kind == BodyKind::MinorMoon {
            if crater_index < major_crater_count {
                random.range_f32(0.052, 0.115)
            } else {
                random.range_f32(0.012, 0.043)
            }
        } else if crater_index < major_crater_count {
            random.range_f32(0.075, 0.16)
        } else {
            random.range_f32(0.035, 0.075)
        };
        *crater = center.extend(radius);
    }

    let storm_count = gas_traits.map_or(0, |traits| traits.storm_count);
    let mut storm_profiles = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    let mut storm_flow_profiles = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    let mut storm_edge_offsets = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    let mut storm_material_seeds = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    if gas_traits.is_some() {
        let irradiation_factor = gas_traits.map_or(0.0, |traits| traits.irradiation_factor);
        let white_cloud_bias = gas_white_cloud_bias(palette.base, palette.accent);
        let whimsy = gas_settings.whimsy as f32;
        let edge_seed_root = storm_dynamics_random.0;
        for (storm_index, feature) in features.iter_mut().take(storm_count).enumerate() {
            let major_storm =
                storm_index == 0 && gas_traits.is_some_and(|traits| traits.has_major_storm);
            let large_storm = major_storm
                || (body_kind == BodyKind::GasGiant && random.range_f32(0.0, 1.0) < 0.10);
            let z = random.range_f32(-0.72, 0.72);
            let longitude = random.range_f32(0.0, std::f32::consts::TAU);
            let horizontal = (1.0 - z * z).sqrt();
            let center = Vec3::new(
                horizontal * longitude.cos(),
                horizontal * longitude.sin(),
                z,
            );
            let radius = if major_storm {
                random.range_f32(0.145, 0.235)
            } else if large_storm {
                random.range_f32(0.095, 0.17)
            } else if storm_index == 0 {
                random.range_f32(
                    0.04 + irradiation_factor * 0.02,
                    0.075 + irradiation_factor * 0.025,
                )
            } else {
                random.range_f32(0.035, 0.075)
            };
            *feature = center.extend(radius);

            // Vortices are equally likely to be near-round or strongly zonal.
            // Aspect is area-preserving in the shader so changing the shape does
            // not silently change the storm's overall footprint.
            let aspect_ratio = if random.range_f32(0.0, 1.0) < 0.5 {
                random.range_f32(0.88, 1.32)
            } else {
                random.range_f32(1.7, 2.8)
            };
            let edge_softness = if major_storm {
                random.range_f32(0.10, 0.78)
            } else if large_storm {
                random.range_f32(0.14, 0.78)
            } else {
                random.range_f32(0.30, 0.98)
            };
            let irregularity = random.range_f32(0.72, 1.32);
            let prominence = if major_storm {
                random.range_f32(0.98, 1.24)
            } else if large_storm {
                random.range_f32(0.88, 1.28)
            } else {
                random.range_f32(0.68, 1.18)
            };
            storm_profiles[storm_index] =
                Vec4::new(aspect_ratio.sqrt(), edge_softness, irregularity, prominence);

            // The signed integer harmonic keeps the local circulation phase
            // continuous as the parent gas flow wraps through full turns.
            let circulation_sign = if storm_dynamics_random.range_f32(0.0, 1.0) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let circulation_harmonic = storm_dynamics_random.range_f32(1.0, 3.999).floor();
            let circulation_rate = circulation_sign * circulation_harmonic;
            let circulation_strength = if major_storm {
                storm_dynamics_random.range_f32(0.72, 1.0)
            } else if large_storm {
                storm_dynamics_random.range_f32(0.56, 0.88)
            } else {
                storm_dynamics_random.range_f32(0.36, 0.74)
            };
            let white_trail_strength = if body_kind == BodyKind::BrownDwarf {
                0.0
            } else if major_storm {
                storm_dynamics_random.range_f32(0.32, 0.78)
            } else {
                let white_trail_probability =
                    (0.16 + whimsy * 0.24 + white_cloud_bias).clamp(0.0, 0.9);
                if storm_dynamics_random.range_f32(0.0, 1.0) < white_trail_probability {
                    storm_dynamics_random.range_f32(0.24, 0.76)
                } else {
                    0.0
                }
            };
            let white_core_probability = if body_kind == BodyKind::BrownDwarf {
                0.0
            } else {
                (0.035
                    + whimsy * 0.14
                    + white_cloud_bias * 0.4
                    + if major_storm { 0.16 } else { 0.0 })
                .clamp(0.0, 0.75)
            };
            let white_core_strength =
                if storm_dynamics_random.range_f32(0.0, 1.0) < white_core_probability {
                    storm_dynamics_random.range_f32(0.30, 0.72)
                } else {
                    0.0
                };
            storm_flow_profiles[storm_index] = Vec4::new(
                circulation_rate,
                circulation_strength,
                white_trail_strength,
                white_core_strength,
            );

            // Keep edge motion independent of the existing storm-dynamics draw
            // order. Each stable slot receives its own stream derived from the
            // storm-dynamics seed.
            let slot_seed = mix_seed(
                edge_seed_root ^ 0xb09c_4f12_7a65_d3e1 ^ (storm_index as u64).rotate_left(29),
            );
            let mut edge_random = AppearanceRandom(slot_seed);
            storm_edge_offsets[storm_index] = Vec4::new(
                edge_random.range_f32(0.0, std::f32::consts::TAU),
                edge_random.range_f32(0.0, std::f32::consts::TAU),
                edge_random.range_f32(0.0, std::f32::consts::TAU),
                edge_random.range_f32(0.0, std::f32::consts::TAU),
            );

            // Interior material gets its own per-slot stream so added cloud
            // structure cannot shift the established storm-dynamics draws.
            let material_seed = mix_seed(
                edge_seed_root ^ 0x7d31_6a94_c2e8_5bf0 ^ (storm_index as u64).rotate_left(17),
            );
            let mut material_random = AppearanceRandom(material_seed);
            storm_material_seeds[storm_index] = Vec4::new(
                material_random.range_f32(0.0, std::f32::consts::TAU),
                material_random.range_f32(0.0, std::f32::consts::TAU),
                material_random.range_f32(0.0, std::f32::consts::TAU),
                material_random.range_f32(0.0, 1.0),
            );
        }
    }

    let relief_strength = match body_kind {
        BodyKind::RockyPlanet => random.range_f32(0.85, 1.15),
        BodyKind::RockyMoon => random.range_f32(0.95, 1.25),
        BodyKind::IcyMoon => random.range_f32(0.65, 0.95),
        _ => 0.0,
    };
    let gas_traits = gas_traits.unwrap_or(GasGiantTraits {
        storm_color_srgb: palette.accent,
        storm_colors_srgb: [[0.0; 3]; MAX_GAS_GIANT_STORMS],
        has_major_storm: false,
        band_palette_srgb: [[0.0; 3]; MAX_GAS_GIANT_BANDS],
        band_traits: [[0.0; 4]; MAX_GAS_GIANT_BANDS],
        jet_speed_multipliers: [0.0; MAX_GAS_GIANT_BANDS],
        band_count: 0.0,
        turbulence_strength: 0.0,
        storm_strength: 0.0,
        cloud_relief_strength: 0.0,
        cloud_wind_speed_m_s: 0.0,
        cloud_wind_shear: 0.0,
        cloud_fine_turnover_multiplier: 1.0,
        storm_count: 0,
        irradiation_factor: 0.0,
    });
    SurfaceFeatures {
        features,
        crater_count,
        storm_count,
        storm_profiles,
        storm_flow_profiles,
        storm_edge_offsets,
        storm_material_seeds,
        relief_strength,
        gas_traits,
    }
}
