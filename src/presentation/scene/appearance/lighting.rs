use super::super::state::PresentationState;
use super::cloud_wind::GAS_TEMPORAL_FILTER_STRENGTH;
use super::gas_giant::{MAX_GAS_GIANT_BANDS, MAX_GAS_GIANT_STORMS};
use super::ring_material::RingLightingUniform;
use super::stellar_shadow::StellarShadowUniform;
use super::{
    presentation_illumination_luminosity_w, surface::SurfaceAppearance,
    surface_features::SURFACE_FEATURE_COUNT,
};
use crate::presentation::DisplayScale;
use crate::universe::{ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, SOLAR_LUMINOSITY_W};
use bevy::material::OpaqueRendererMethod;
use bevy::math::DVec3;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const SOLAR_ILLUMINANCE_AT_ONE_AU_LUX: f64 = 127_000.0;
/// Minimum star-light cutoff radius from a light source, in system-scene display units.
pub(in crate::presentation::scene) const STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS: f32 = 4_096.0;
pub(in crate::presentation::scene) const DEFAULT_AMBIENT_COLOR_SRGB: [f32; 3] = [0.25, 0.30, 0.42];
pub(in crate::presentation::scene) const DEFAULT_AMBIENT_BRIGHTNESS: f32 = 0.8;
const SOLAR_MAPPED_SHADER_PATH: &str = "shaders/solar_mapped_material.wesl";

pub(in crate::presentation::scene) type SolarMappedMaterial =
    ExtendedMaterial<StandardMaterial, SolarMappedLighting>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct SolarMappedLighting {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: SolarMappedUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct SolarMappedUniform {
    pub(in crate::presentation::scene) position_transform: Vec4,
    pub(in crate::presentation::scene) surface: Vec4,
    pub(in crate::presentation::scene) noise_offset: Vec4,
    pub(in crate::presentation::scene) illumination: Vec4,
    pub(in crate::presentation::scene) accent_color: Vec4,
    pub(in crate::presentation::scene) storm_colors: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_flow_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_edge_offsets: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_material_seeds: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_runtime_centers: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_runtime_winds: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) storm_runtime_phases: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene) band_palette: [Vec4; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene) band_traits: [Vec4; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene) jet_speed_profiles: [Vec4; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene) relief: Vec4,
    pub(in crate::presentation::scene) gas: Vec4,
    pub(in crate::presentation::scene) gas_style: Vec4,
    pub(in crate::presentation::scene) gas_flow: Vec4,
    pub(in crate::presentation::scene) gas_motion: Vec4,
    pub(in crate::presentation::scene) lod: Vec4,
    pub(in crate::presentation::scene) features: [Vec4; SURFACE_FEATURE_COUNT],
    pub(in crate::presentation::scene) ring_lighting: RingLightingUniform,
    pub(in crate::presentation::scene) stellar_shadows: StellarShadowUniform,
}

impl SolarMappedUniform {
    pub(in crate::presentation::scene) fn from_appearance(appearance: SurfaceAppearance) -> Self {
        let accent = Color::srgb(
            appearance.accent_color_srgb[0],
            appearance.accent_color_srgb[1],
            appearance.accent_color_srgb[2],
        )
        .to_linear();
        let storm_colors = std::array::from_fn(|index| {
            let storm = Color::srgb(
                appearance.storm_colors_srgb[index][0],
                appearance.storm_colors_srgb[index][1],
                appearance.storm_colors_srgb[index][2],
            )
            .to_linear();
            let major_storm = appearance.has_major_storm && index == 0;
            Vec4::new(
                storm.red,
                storm.green,
                storm.blue,
                if major_storm { 1.0 } else { 0.0 },
            )
        });
        let band_palette = std::array::from_fn(|index| {
            let band = Color::srgb(
                appearance.band_palette_srgb[index][0],
                appearance.band_palette_srgb[index][1],
                appearance.band_palette_srgb[index][2],
            )
            .to_linear();
            Vec4::new(band.red, band.green, band.blue, 1.0)
        });
        let band_traits =
            std::array::from_fn(|index| Vec4::from_array(appearance.band_traits[index]));
        let jet_speed_profiles = std::array::from_fn(|index| {
            Vec4::new(appearance.jet_speed_multipliers[index], 0.0, 0.0, 0.0)
        });
        let storm_runtime_centers = std::array::from_fn(|index| {
            if index < appearance.storm_count {
                appearance.features[index].truncate().extend(0.0)
            } else {
                Vec4::ZERO
            }
        });
        let storm_runtime_phases = std::array::from_fn(|index| {
            if index < appearance.storm_count {
                Vec4::new(
                    appearance.storm_material_seeds[index].x,
                    appearance.storm_material_seeds[index].y,
                    appearance.storm_edge_offsets[index].w,
                    0.0,
                )
            } else {
                Vec4::ZERO
            }
        });
        Self {
            position_transform: Vec4::new(1.0, 0.0, 0.0, 0.0),
            surface: Vec4::new(
                appearance.shader_kind,
                appearance.band_strength,
                appearance.crater_strength,
                appearance.noise_strength,
            ),
            noise_offset: appearance
                .noise_offset
                .extend(appearance.storm_count as f32),
            // X is mapped stellar lighting; Y is render-space self-emission; Z is
            // the resolved-to-point fade for luminous system-center meshes.
            illumination: Vec4::new(
                1.0,
                appearance.brown_dwarf_emission_strength.unwrap_or(1.0),
                1.0,
                1.0,
            ),
            accent_color: Vec4::new(accent.red, accent.green, accent.blue, 1.0),
            storm_colors,
            storm_profiles: appearance.storm_profiles,
            storm_flow_profiles: appearance.storm_flow_profiles,
            storm_edge_offsets: appearance.storm_edge_offsets,
            storm_material_seeds: appearance.storm_material_seeds,
            storm_runtime_centers,
            storm_runtime_winds: [Vec4::ZERO; MAX_GAS_GIANT_STORMS],
            storm_runtime_phases,
            band_palette,
            band_traits,
            jet_speed_profiles,
            relief: Vec4::new(appearance.relief_strength, 0.008, 0.0025, 0.14),
            gas: Vec4::new(
                appearance.band_count,
                appearance.turbulence_strength,
                appearance.cloud_relief_strength,
                appearance.storm_strength,
            ),
            gas_style: Vec4::new(
                if appearance.marbled_style { 1.0 } else { 0.0 },
                0.0,
                0.0,
                0.0,
            ),
            gas_flow: Vec4::new(
                0.0,
                appearance.cloud_wind_shear,
                appearance.cloud_wind_speed_m_s,
                0.0,
            ),
            gas_motion: Vec4::new(0.0, 0.0, GAS_TEMPORAL_FILTER_STRENGTH, 0.0),
            lod: Vec4::ZERO,
            features: appearance.features,
            ring_lighting: RingLightingUniform::default(),
            stellar_shadows: StellarShadowUniform::default(),
        }
    }
}

impl MaterialExtension for SolarMappedLighting {
    fn vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }
}

pub(in crate::presentation::scene) fn body_material_for_kind(
    kind: BodyKind,
    appearance: SurfaceAppearance,
) -> StandardMaterial {
    let mut material = match kind {
        BodyKind::Star => StandardMaterial {
            base_color: Color::srgb(1.0, 0.65, 0.24),
            emissive: LinearRgba::rgb(4.0, 1.7, 0.45),
            ..default()
        },
        BodyKind::BrownDwarf => {
            let color = Color::srgb(
                appearance.base_color_srgb[0],
                appearance.base_color_srgb[1],
                appearance.base_color_srgb[2],
            );
            StandardMaterial {
                base_color: color,
                unlit: true,
                ..default()
            }
        }
        BodyKind::BlackHole => StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::BLACK,
            perceptual_roughness: 1.0,
            ..default()
        },
        _ => StandardMaterial::from(Color::srgb(
            appearance.base_color_srgb[0],
            appearance.base_color_srgb[1],
            appearance.base_color_srgb[2],
        )),
    };
    if !matches!(kind, BodyKind::Star | BodyKind::BlackHole) {
        material.perceptual_roughness = match kind {
            BodyKind::GasGiant => 0.72,
            BodyKind::IcyMoon => 0.84,
            BodyKind::RockyPlanet | BodyKind::RockyMoon | BodyKind::MinorMoon => 0.92,
            BodyKind::BrownDwarf => 0.58,
            BodyKind::WhiteDwarf | BodyKind::NeutronStar => 0.45,
            BodyKind::Star | BodyKind::BlackHole => unreachable!(),
        };
    }
    // The lighting extension operates on physicalized positions in its forward fragment shader.
    material.opaque_render_method = OpaqueRendererMethod::Forward;
    material
}

const MAX_PRESENTATION_ILLUMINATION_GAIN: f64 = 64.0;

pub(in crate::presentation::scene) fn presentation_illumination_gain(
    body_kind: BodyKind,
    physical_position_m: DVec3,
    system_display_position: DVec3,
    physical_orbit_blend: f32,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    if body_kind.is_system_center() {
        return 1.0;
    }

    let mut physical_irradiance = 0.0_f64;
    let mut display_irradiance = 0.0_f64;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if !star_link.kind.is_system_center() {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(star_physical_position) = presentation.physical_positions_m.get(star_index) else {
            continue;
        };
        let Some(star_display_position) = presentation.system_display_positions.get(star_index)
        else {
            continue;
        };
        let Some(luminosity_w) = presentation_illumination_luminosity_w(star) else {
            continue;
        };
        let physical_distance_m = physical_position_m
            .distance(*star_physical_position)
            .max(1.0);
        let display_distance_m = system_display_position.distance(*star_display_position)
            * DisplayScale::METERS_PER_DISPLAY_UNIT;
        let display_distance_m = display_distance_m.clamp(1.0, ASTRONOMICAL_UNIT_M);
        physical_irradiance += luminosity_w / physical_distance_m.powi(2);
        display_irradiance += luminosity_w / display_distance_m.powi(2);
    }

    if !physical_irradiance.is_finite()
        || physical_irradiance <= 0.0
        || !display_irradiance.is_finite()
    {
        return 1.0;
    }

    let requested_gain = (display_irradiance / physical_irradiance).max(1.0);
    let correction = (requested_gain.min(MAX_PRESENTATION_ILLUMINATION_GAIN) - 1.0)
        .mul_add(f64::from(1.0 - physical_orbit_blend.clamp(0.0, 1.0)), 1.0);
    correction as f32
}

pub(in crate::presentation::scene) fn solar_luminous_power_lm(luminosity_w: f64) -> f32 {
    let luminosity_ratio = luminosity_w / SOLAR_LUMINOSITY_W;
    let astronomical_unit_display_units =
        ASTRONOMICAL_UNIT_M / DisplayScale::METERS_PER_DISPLAY_UNIT;
    // Keep even deliberately extreme luminosity overrides finite in the renderer.
    (SOLAR_ILLUMINANCE_AT_ONE_AU_LUX
        * 4.0
        * std::f64::consts::PI
        * astronomical_unit_display_units.powi(2)
        * luminosity_ratio)
        .min(1.0e30) as f32
}
