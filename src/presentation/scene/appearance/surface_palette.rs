use super::{
    brown_dwarf::generate_brown_dwarf_palette,
    central_object::central_object_presentation_input,
    gas_giant::{
        AppearancePalette, GasGiantTraits, generate_gas_giant_cloud_wind,
        generate_gas_giant_jet_speed_multipliers, generate_gas_giant_palette,
        mean_gas_giant_irradiation_factor,
    },
    minor_moon_palette::generate_minor_moon_palette,
    seed::{AppearanceRandom, mix_seed, surface_seed},
    star::blackbody_color_srgb,
};
use crate::universe::{BodyKind, BodyPath, BodyRecord, GasGiantAppearanceSettings};

const GAS_GIANT_JET_PROFILE_APPEARANCE_VERSION: u32 = 20;
const GAS_GIANT_STYLE_APPEARANCE_VERSION: u32 = 21;
const DEFAULT_SCENARIO_SYSTEM_ID: u64 = 1;
const DEFAULT_SCENARIO_SEED: u64 = 1225;
const DEFAULT_JOVIAN_PLANET_INDEX: u8 = 0;
const GAS_GIANT_JET_PROFILE_SEED_SALT: u64 = 0x8f3f_73b5_cf1c_9ade;
const GAS_GIANT_MARBLED_STYLE_SEED_SALT: u64 = 0x27b4_5d91_c86a_30ef;

pub(super) struct SurfacePalette {
    pub(super) profile: &'static str,
    pub(super) shader_kind: f32,
    pub(super) palette: AppearancePalette,
    pub(super) gas_traits: Option<GasGiantTraits>,
    pub(super) marbled_style: bool,
    pub(super) brown_dwarf_cloud_sedimentation_efficiency: Option<f32>,
    pub(super) brown_dwarf_log_surface_gravity_cgs: Option<f32>,
    pub(super) brown_dwarf_emission_strength: Option<f32>,
    pub(super) random: AppearanceRandom,
}

pub(super) fn generate_surface_palette(
    system_seed: u64,
    body: &BodyRecord,
    stellar_luminosity_w: f64,
    gas_settings: GasGiantAppearanceSettings,
    generation_seed: u64,
) -> SurfacePalette {
    let mut random = AppearanceRandom(generation_seed);
    let mut gas_traits = None;
    let mut marbled_style = false;
    let mut brown_dwarf_cloud_sedimentation_efficiency = None;
    let mut brown_dwarf_log_surface_gravity_cgs = None;
    let mut brown_dwarf_emission_strength = None;
    let (profile, shader_kind, palette) = match body.kind {
        BodyKind::Star => (
            "stellar-emissive",
            0.0,
            AppearancePalette {
                profile: "stellar-emissive",
                base: [1.0, 0.65, 0.24],
                accent: [1.0, 0.65, 0.24],
                bands: 0.0,
                craters: 0.0,
                noise: 0.0,
            },
        ),
        BodyKind::BrownDwarf => {
            let brown_dwarf = generate_brown_dwarf_palette(body, &mut random);
            brown_dwarf_cloud_sedimentation_efficiency =
                Some(brown_dwarf.cloud_sedimentation_efficiency);
            brown_dwarf_log_surface_gravity_cgs = brown_dwarf.log_surface_gravity_cgs;
            brown_dwarf_emission_strength = Some(brown_dwarf.emission_strength);
            gas_traits = Some(brown_dwarf.gas_traits);
            (brown_dwarf.palette.profile, 2.0, brown_dwarf.palette)
        }
        BodyKind::WhiteDwarf => {
            let base = central_object_presentation_input(system_seed, body)
                .and_then(|input| input.effective_temperature_k)
                .map(blackbody_color_srgb)
                .unwrap_or([1.0; 3]);
            (
                "white-dwarf-photosphere",
                0.0,
                AppearancePalette {
                    profile: "white-dwarf-photosphere",
                    base,
                    accent: base.map(|channel| channel + (1.0 - channel) * 0.12),
                    bands: 0.0,
                    craters: 0.0,
                    noise: 0.0,
                },
            )
        }
        BodyKind::NeutronStar => {
            let base = central_object_presentation_input(system_seed, body)
                .map(|input| input.display_color_srgb())
                .unwrap_or([1.0; 3]);
            (
                "neutron-star-photosphere",
                0.0,
                AppearancePalette {
                    profile: "neutron-star-photosphere",
                    base,
                    accent: base.map(|channel| channel + (1.0 - channel) * 0.12),
                    bands: 0.0,
                    craters: 0.0,
                    noise: 0.0,
                },
            )
        }
        BodyKind::BlackHole => (
            "black-hole-fixture",
            0.0,
            AppearancePalette {
                profile: "black-hole-fixture",
                base: [0.001, 0.001, 0.002],
                accent: [0.01, 0.01, 0.02],
                bands: 0.0,
                craters: 0.0,
                noise: 0.0,
            },
        ),
        BodyKind::GasGiant => {
            let irradiation_factor = mean_gas_giant_irradiation_factor(body, stellar_luminosity_w);
            // Keep a guaranteed major vortex in the default seed-42 showcase;
            // all other giants retain the regular one-in-five sample chance.
            let ensure_major_storm = system_seed == DEFAULT_SCENARIO_SEED
                && body.id.system.0 == DEFAULT_SCENARIO_SYSTEM_ID
                && matches!(
                    body.id.path,
                    BodyPath::Planet {
                        index: DEFAULT_JOVIAN_PLANET_INDEX
                    }
                );
            let (palette, mut traits) = generate_gas_giant_palette(
                &mut random,
                irradiation_factor,
                gas_settings,
                ensure_major_storm,
            );
            let marbled_style_probability = gas_settings
                .marbled_style_probability
                .map(|probability| probability as f32)
                .unwrap_or_else(|| (0.08 + 0.42 * gas_settings.whimsy) as f32);
            let mut style_random = AppearanceRandom(mix_seed(
                surface_seed(system_seed, body.id, GAS_GIANT_STYLE_APPEARANCE_VERSION)
                    ^ GAS_GIANT_MARBLED_STYLE_SEED_SALT,
            ));
            marbled_style = style_random.range_f32(0.0, 1.0) < marbled_style_probability;
            let mut jet_random = AppearanceRandom(mix_seed(
                surface_seed(
                    system_seed,
                    body.id,
                    GAS_GIANT_JET_PROFILE_APPEARANCE_VERSION,
                ) ^ GAS_GIANT_JET_PROFILE_SEED_SALT,
            ));
            traits.jet_speed_multipliers =
                generate_gas_giant_jet_speed_multipliers(&mut jet_random);
            let (wind_speed_m_s, wind_shear) =
                generate_gas_giant_cloud_wind(&mut random, body, stellar_luminosity_w);
            traits.cloud_wind_speed_m_s = wind_speed_m_s;
            traits.cloud_wind_shear = wind_shear;
            gas_traits = Some(traits);
            (
                if marbled_style {
                    "marbled-cloud-flow"
                } else {
                    palette.profile
                },
                2.0,
                palette,
            )
        }
        BodyKind::RockyPlanet => {
            let palette = match random.next_u64() % 4 {
                0 => AppearancePalette {
                    profile: "basalt",
                    base: [0.31, 0.34, 0.36],
                    accent: [0.45, 0.47, 0.48],
                    bands: 0.0,
                    craters: 0.34,
                    noise: 0.34,
                },
                1 => AppearancePalette {
                    profile: "iron-rust",
                    base: [0.42, 0.28, 0.20],
                    accent: [0.58, 0.42, 0.30],
                    bands: 0.0,
                    craters: 0.38,
                    noise: 0.36,
                },
                2 => AppearancePalette {
                    profile: "dry-silicate",
                    base: [0.50, 0.42, 0.30],
                    accent: [0.65, 0.57, 0.44],
                    bands: 0.0,
                    craters: 0.30,
                    noise: 0.30,
                },
                _ => AppearancePalette {
                    profile: "dark-regolith",
                    base: [0.27, 0.30, 0.33],
                    accent: [0.41, 0.44, 0.46],
                    bands: 0.0,
                    craters: 0.42,
                    noise: 0.33,
                },
            };
            (palette.profile, 1.0, palette)
        }
        BodyKind::RockyMoon => {
            let palette = match random.next_u64() % 3 {
                0 => AppearancePalette {
                    profile: "lunar-regolith",
                    base: [0.39, 0.40, 0.41],
                    accent: [0.56, 0.56, 0.54],
                    bands: 0.0,
                    craters: 0.82,
                    noise: 0.28,
                },
                1 => AppearancePalette {
                    profile: "charcoal-regolith",
                    base: [0.25, 0.27, 0.29],
                    accent: [0.40, 0.42, 0.44],
                    bands: 0.0,
                    craters: 0.92,
                    noise: 0.32,
                },
                _ => AppearancePalette {
                    profile: "warm-regolith",
                    base: [0.42, 0.34, 0.27],
                    accent: [0.57, 0.48, 0.39],
                    bands: 0.0,
                    craters: 0.78,
                    noise: 0.30,
                },
            };
            (palette.profile, 1.0, palette)
        }
        BodyKind::MinorMoon => {
            let material = body
                .minor_moon_properties
                .map(|properties| properties.material);
            let palette = generate_minor_moon_palette(material, &mut random);
            (palette.profile, 4.0, palette)
        }
        BodyKind::IcyMoon => {
            let palette = match random.next_u64() % 3 {
                0 => AppearancePalette {
                    profile: "blue-ice",
                    base: [0.43, 0.56, 0.66],
                    accent: [0.62, 0.73, 0.79],
                    bands: 0.0,
                    craters: 0.40,
                    noise: 0.23,
                },
                1 => AppearancePalette {
                    profile: "pale-ice",
                    base: [0.62, 0.67, 0.68],
                    accent: [0.76, 0.79, 0.78],
                    bands: 0.0,
                    craters: 0.26,
                    noise: 0.18,
                },
                _ => AppearancePalette {
                    profile: "warm-ice",
                    base: [0.57, 0.49, 0.39],
                    accent: [0.70, 0.63, 0.53],
                    bands: 0.0,
                    craters: 0.31,
                    noise: 0.20,
                },
            };
            (palette.profile, 3.0, palette)
        }
    };
    SurfacePalette {
        profile,
        shader_kind,
        palette,
        gas_traits,
        marbled_style,
        brown_dwarf_cloud_sedimentation_efficiency,
        brown_dwarf_log_surface_gravity_cgs,
        brown_dwarf_emission_strength,
        random,
    }
}
