use super::brown_dwarf_color::brown_dwarf_spectrum_color_srgb;
use super::gas_giant::{
    AppearancePalette, GasGiantTraits, generate_gas_giant_jet_speed_multipliers,
};
use super::gas_palette::{interpolate_color, vary_gas_palette_color};
use super::seed::AppearanceRandom;
use crate::universe::{
    BodyRecord, GRAVITATIONAL_CONSTANT, SOLAR_LUMINOSITY_W, effective_temperature_k,
};

/// Render-space emission gain per square root of the dimensionless luminosity ratio L/L_sun.
const BROWN_DWARF_EMISSION_SCALE: f64 = 40.0;
/// Keeps resolved cloud detail visible without changing physical luminosity or scene lighting.
const BROWN_DWARF_EMISSION_MIN: f32 = 0.45;
const BROWN_DWARF_EMISSION_MAX: f32 = 0.80;
const BROWN_DWARF_MANTLE_COLOR_SRGB: [f32; 3] = [0.44, 0.26, 0.35];
const BROWN_DWARF_MINERAL_CLOUD_COLOR_SRGB: [f32; 3] = [0.53, 0.27, 0.25];

pub(super) struct BrownDwarfPalette {
    pub(super) palette: AppearancePalette,
    pub(super) gas_traits: GasGiantTraits,
    pub(super) cloud_sedimentation_efficiency: f32,
    pub(super) log_surface_gravity_cgs: Option<f32>,
    pub(super) emission_strength: f32,
}

pub(super) fn generate_brown_dwarf_palette(
    body: &BodyRecord,
    random: &mut AppearanceRandom,
) -> BrownDwarfPalette {
    let temperature_k = body
        .luminosity_w
        .and_then(|luminosity_w| effective_temperature_k(luminosity_w, body.radius_m))
        .unwrap_or(1_000.0);
    let cloud_sedimentation_efficiency =
        sample_cloud_sedimentation_efficiency(temperature_k, random);
    let thick_cloud_weight = ((8.0 - cloud_sedimentation_efficiency) / 7.0).clamp(0.0, 1.0);
    let transition_patchiness =
        (1.0 - (temperature_k - 1_200.0).abs() / 500.0).clamp(0.0, 1.0) as f32;
    let spectrum_color = brown_dwarf_spectrum_color_srgb(temperature_k);
    // Keep the spectrum as the hue anchor, then soften it with warm atmospheric
    // tones so the rendered surface has room for distinct magenta cloud accents.
    let base = interpolate_color(
        spectrum_color,
        BROWN_DWARF_MANTLE_COLOR_SRGB,
        random.range_f32(0.50, 0.62),
    );
    let accent = vary_gas_palette_color(
        spectrum_color,
        random.range_f32(-0.050, -0.025),
        random.range_f32(0.82, 0.96),
        random.range_f32(1.00, 1.10),
    );
    let band_palette_srgb = std::array::from_fn(|band_index| {
        let is_bright_zone = band_index % 2 == 0;
        let color = if is_bright_zone {
            interpolate_color(base, accent, random.range_f32(0.42, 0.66))
        } else {
            interpolate_color(
                base,
                BROWN_DWARF_MINERAL_CLOUD_COLOR_SRGB,
                random.range_f32(0.38, 0.66),
            )
        };
        let value_scale = if is_bright_zone {
            random.range_f32(0.98, 1.06)
        } else {
            random.range_f32(0.94, 1.02)
        };
        std::array::from_fn(|channel| (color[channel] * value_scale).clamp(0.0, 1.0))
    });
    let band_traits = std::array::from_fn(|_| {
        [
            random.range_f32(-0.08, 0.08),
            random.range_f32(0.84, 1.16),
            random.range_f32(0.84, 1.16),
            random.range_f32(0.97, 1.03),
        ]
    });
    let storm_count = if random.range_f32(0.0, 1.0) < 0.25 + 0.45 * transition_patchiness {
        2
    } else {
        1
    };
    let storm_colors_srgb = std::array::from_fn(|storm_index| {
        let value_scale = if storm_index < storm_count {
            random.range_f32(0.96, 1.08)
        } else {
            1.0
        };
        let color = vary_gas_palette_color(
            accent,
            random.range_f32(-0.015, 0.015),
            random.range_f32(0.90, 1.10),
            value_scale,
        );
        color
    });
    let mut jet_random = AppearanceRandom(random.next_u64());
    let jet_speed_multipliers = generate_gas_giant_jet_speed_multipliers(&mut jet_random);
    let palette = AppearancePalette {
        profile: "brown-dwarf-cloud-atmosphere",
        base,
        accent,
        bands: (0.16 + thick_cloud_weight * 0.16 + random.range_f32(-0.02, 0.03))
            .clamp(0.14, 0.36),
        craters: 0.0,
        noise: 0.10 + random.range_f32(0.0, 0.08),
    };
    let gas_traits = GasGiantTraits {
        storm_color_srgb: accent,
        storm_colors_srgb,
        has_major_storm: false,
        band_palette_srgb,
        band_traits,
        jet_speed_multipliers,
        band_count: random.range_f32(6.0, 10.0),
        turbulence_strength: 0.20
            + transition_patchiness * 0.16
            + random.range_f32(0.0, 0.16),
        storm_strength: random.range_f32(0.16, 0.34),
        cloud_relief_strength: 0.0015
            + thick_cloud_weight * 0.002
            + random.range_f32(0.0, 0.001),
        cloud_wind_speed_m_s: random.range_f32(300.0, 500.0),
        cloud_wind_shear: random.range_f32(0.08, 0.24),
        cloud_fine_turnover_multiplier: random.range_f32(0.90, 1.45),
        storm_count,
        irradiation_factor: 0.0,
    };
    let log_surface_gravity_cgs = if body.mass_kg.is_finite()
        && body.mass_kg > 0.0
        && body.radius_m.is_finite()
        && body.radius_m > 0.0
    {
        let gravity_cgs = GRAVITATIONAL_CONSTANT * body.mass_kg / body.radius_m.powi(2) * 100.0;
        gravity_cgs.is_finite().then_some(gravity_cgs.log10() as f32)
    } else {
        None
    };
    let emission_strength = body
        .luminosity_w
        .filter(|luminosity_w| luminosity_w.is_finite() && *luminosity_w > 0.0)
        .map(|luminosity_w| {
            (BROWN_DWARF_EMISSION_SCALE * (luminosity_w / SOLAR_LUMINOSITY_W).sqrt()) as f32
        })
        .unwrap_or(BROWN_DWARF_EMISSION_MIN)
        .clamp(BROWN_DWARF_EMISSION_MIN, BROWN_DWARF_EMISSION_MAX);

    BrownDwarfPalette {
        palette,
        gas_traits,
        cloud_sedimentation_efficiency,
        log_surface_gravity_cgs,
        emission_strength,
    }
}

fn sample_cloud_sedimentation_efficiency(
    temperature_k: f64,
    random: &mut AppearanceRandom,
) -> f32 {
    let support: &[f32] = if temperature_k >= 1_400.0 {
        &[1.0, 2.0, 3.0, 4.0]
    } else if temperature_k <= 900.0 {
        &[4.0, 8.0]
    } else {
        &[1.0, 2.0, 3.0, 4.0, 8.0]
    };
    support[(random.next_u64() as usize) % support.len()]
}
