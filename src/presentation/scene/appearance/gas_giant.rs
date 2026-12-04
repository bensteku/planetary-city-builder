use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyRecord, GasGiantAppearanceSettings, SOLAR_LUMINOSITY_W,
};
use std::f64::consts::TAU;

const GAS_GIANT_MAJOR_STORM_PROBABILITY: f32 = 0.20;
const GAS_GIANT_RETROGRADE_JET_PROBABILITY: f32 = 0.22;
pub(in crate::presentation::scene) const MAX_GAS_GIANT_STORMS: usize = 8;
pub(in crate::presentation::scene) const MAX_GAS_GIANT_BANDS: usize = 10;

use super::{gas_palette::*, seed::AppearanceRandom};

#[derive(Clone, Copy, Debug, PartialEq)]
struct GasStormColorRole {
    hue_range: f32,
    saturation_min: f32,
    saturation_max: f32,
    value_min: f32,
    value_max: f32,
    band_blend_min: f32,
    band_blend_max: f32,
}

fn gas_storm_color_role(
    major_storm: bool,
    whimsy: f32,
    storm_color_is_overridden: bool,
) -> GasStormColorRole {
    if major_storm {
        let (band_blend_min, band_blend_max) = if storm_color_is_overridden {
            (0.02, 0.10)
        } else {
            (0.08, 0.18)
        };
        GasStormColorRole {
            hue_range: 0.018 + whimsy * 0.05,
            saturation_min: 0.94,
            saturation_max: 1.20,
            value_min: 1.10,
            value_max: 1.28,
            band_blend_min,
            band_blend_max,
        }
    } else {
        let (band_blend_min, band_blend_max) = if storm_color_is_overridden {
            (0.10, 0.22)
        } else {
            (0.14, 0.30)
        };
        GasStormColorRole {
            hue_range: 0.045 + whimsy * 0.12,
            saturation_min: 0.70,
            saturation_max: 0.92,
            value_min: 0.82,
            value_max: 0.98,
            band_blend_min,
            band_blend_max,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::presentation::scene::appearance) struct AppearancePalette {
    pub(in crate::presentation::scene::appearance) profile: &'static str,
    pub(in crate::presentation::scene::appearance) base: [f32; 3],
    pub(in crate::presentation::scene::appearance) accent: [f32; 3],
    pub(in crate::presentation::scene::appearance) bands: f32,
    pub(in crate::presentation::scene::appearance) craters: f32,
    pub(in crate::presentation::scene::appearance) noise: f32,
}

#[derive(Clone, Copy)]
pub(in crate::presentation::scene::appearance) struct GasGiantTraits {
    pub(in crate::presentation::scene::appearance) storm_color_srgb: [f32; 3],
    pub(in crate::presentation::scene::appearance) storm_colors_srgb:
        [[f32; 3]; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation::scene::appearance) has_major_storm: bool,
    pub(in crate::presentation::scene::appearance) band_palette_srgb:
        [[f32; 3]; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene::appearance) band_traits: [[f32; 4]; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene::appearance) jet_speed_multipliers:
        [f32; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation::scene::appearance) band_count: f32,
    pub(in crate::presentation::scene::appearance) turbulence_strength: f32,
    pub(in crate::presentation::scene::appearance) storm_strength: f32,
    pub(in crate::presentation::scene::appearance) cloud_relief_strength: f32,
    pub(in crate::presentation::scene::appearance) cloud_wind_speed_m_s: f32,
    pub(in crate::presentation::scene::appearance) cloud_wind_shear: f32,
    pub(in crate::presentation::scene::appearance) cloud_fine_turnover_multiplier: f32,
    pub(in crate::presentation::scene::appearance) storm_count: usize,
    pub(in crate::presentation::scene::appearance) irradiation_factor: f32,
}

fn mean_gas_giant_log10_irradiation_flux(
    body: &BodyRecord,
    stellar_luminosity_w: f64,
) -> Option<f64> {
    let Some(orbit) = body.orbit else {
        return None;
    };
    if stellar_luminosity_w <= 0.0 || !stellar_luminosity_w.is_finite() {
        return None;
    }

    let semi_major_axis_au = orbit.semi_major_axis_m / ASTRONOMICAL_UNIT_M;
    if semi_major_axis_au <= 0.0 || !semi_major_axis_au.is_finite() {
        return None;
    }

    // Time-averaged inverse-square flux for a Kepler ellipse. The luminosity sum
    // is a low-cost tendency for multi-star systems, not a climate solution.
    Some(
        (stellar_luminosity_w / SOLAR_LUMINOSITY_W).log10()
            - 2.0 * semi_major_axis_au.log10()
            - 0.5 * (1.0 - orbit.eccentricity * orbit.eccentricity).log10(),
    )
}

pub(in crate::presentation::scene::appearance) fn mean_gas_giant_irradiation_factor(
    body: &BodyRecord,
    stellar_luminosity_w: f64,
) -> f32 {
    let Some(log10_flux) = mean_gas_giant_log10_irradiation_flux(body, stellar_luminosity_w) else {
        return 0.0;
    };
    ((log10_flux + 3.0) / 2.5).clamp(0.0, 1.0) as f32
}

pub(in crate::presentation::scene::appearance) fn generate_gas_giant_cloud_wind(
    random: &mut AppearanceRandom,
    body: &BodyRecord,
    stellar_luminosity_w: f64,
) -> (f32, f32) {
    let log10_flux = mean_gas_giant_log10_irradiation_flux(body, stellar_luminosity_w)
        .unwrap_or(-6.0)
        .clamp(-12.0, 12.0);
    let stellar_flux = 10.0_f64.powf(log10_flux);
    let equilibrium_temperature_k = 278.3 * stellar_flux.powf(0.25);
    let irradiation_wind_m_s = 350.0 * (equilibrium_temperature_k / 278.3 - 1.0).max(0.0).sqrt();
    let intrinsic_wind_m_s = random.range_f32(150.0, 500.0);
    let rotation_rate = body.spin.angular_speed_rad_s.abs();
    let reference_rotation_rate = TAU / (9.925 * 3_600.0);
    let rotation_factor = (rotation_rate / reference_rotation_rate)
        .clamp(0.4, 4.0)
        .sqrt()
        .clamp(0.65, 1.6);
    let wind_speed_m_s = ((f64::from(intrinsic_wind_m_s).powi(2) + irradiation_wind_m_s.powi(2))
        .sqrt()
        * f64::from(rotation_factor)
        * f64::from(random.range_f32(0.85, 1.15)))
    .clamp(80.0, 3_500.0) as f32;
    let differential_shear = random.range_f32(0.08, 0.24);
    (wind_speed_m_s, differential_shear)
}

pub(in crate::presentation::scene::appearance) fn generate_gas_giant_jet_speed_multipliers(
    random: &mut AppearanceRandom,
) -> [f32; MAX_GAS_GIANT_BANDS] {
    std::array::from_fn(|_| {
        let retrograde = random.range_f32(0.0, 1.0) < GAS_GIANT_RETROGRADE_JET_PROBABILITY;
        let magnitude = if retrograde {
            random.range_f32(0.65, 1.05)
        } else {
            random.range_f32(0.85, 1.20)
        };
        if retrograde { -magnitude } else { magnitude }
    })
}

pub(in crate::presentation::scene::appearance) fn generate_gas_giant_palette(
    random: &mut AppearanceRandom,
    irradiation_factor: f32,
    settings: GasGiantAppearanceSettings,
    ensure_major_storm: bool,
) -> (AppearancePalette, GasGiantTraits) {
    // Irradiation biases color, but atmosphere chemistry and cloud composition
    // can move an individual world's palette away from the typical ramp.
    let broad_realistic_variation = random.range_f32(0.0, 1.0) < 0.12;
    let irradiation_bias_range = if broad_realistic_variation {
        0.38
    } else {
        0.12
    };
    let palette_irradiation_factor = (irradiation_factor
        + random.range_f32(-irradiation_bias_range, irradiation_bias_range))
    .clamp(0.0, 1.0);
    let mut base = gas_color_ramp(
        [0.20, 0.34, 0.62],
        [0.67, 0.62, 0.52],
        [0.73, 0.61, 0.47],
        palette_irradiation_factor,
    );
    let mut band = gas_color_ramp(
        [0.29, 0.43, 0.73],
        [0.78, 0.71, 0.59],
        [0.83, 0.53, 0.34],
        palette_irradiation_factor,
    );
    let mut storm = gas_color_ramp(
        [0.53, 0.71, 0.94],
        [0.88, 0.68, 0.45],
        [0.98, 0.32, 0.14],
        palette_irradiation_factor,
    );

    let (typical_hue_range, broad_hue_range) = if irradiation_factor < 0.25 {
        ((-0.08, 0.025), (-0.11, 0.025))
    } else if irradiation_factor > 0.65 {
        ((-0.075, 0.075), (-0.15, 0.15))
    } else {
        ((-0.08, 0.08), (-0.18, 0.18))
    };
    let hue_range = if broad_realistic_variation {
        broad_hue_range
    } else {
        typical_hue_range
    };
    let palette_hue_detail_range = if irradiation_factor < 0.25 {
        0.018
    } else {
        0.04
    };
    let saturation_range = if broad_realistic_variation {
        (0.45, 1.55)
    } else {
        (0.68, 1.35)
    };
    let value_range = if broad_realistic_variation {
        (0.68, 1.20)
    } else {
        (0.82, 1.16)
    };
    let shared_hue_offset = random.range_f32(hue_range.0, hue_range.1);
    let shared_saturation_scale = random.range_f32(saturation_range.0, saturation_range.1);
    let shared_value_scale = random.range_f32(value_range.0, value_range.1);
    base = vary_gas_palette_color(
        base,
        shared_hue_offset,
        shared_saturation_scale,
        shared_value_scale,
    );
    band = vary_gas_palette_color(
        band,
        shared_hue_offset + random.range_f32(-palette_hue_detail_range, palette_hue_detail_range),
        shared_saturation_scale * random.range_f32(0.92, 1.16),
        shared_value_scale * random.range_f32(0.92, 1.14),
    );
    storm = vary_gas_palette_color(
        storm,
        shared_hue_offset
            + random.range_f32(
                -palette_hue_detail_range * 1.5,
                palette_hue_detail_range * 1.5,
            ),
        shared_saturation_scale * random.range_f32(0.92, 1.32),
        shared_value_scale * random.range_f32(0.96, 1.20),
    );

    let whimsical_palette = whimsical_gas_palette(random);
    let whimsy = settings.whimsy as f32;
    base = interpolate_color(base, whimsical_palette.0, whimsy);
    band = interpolate_color(band, whimsical_palette.1, whimsy);
    storm = interpolate_color(storm, whimsical_palette.2, whimsy);

    let base = settings.base_color_srgb.unwrap_or(base);
    let band = settings.band_color_srgb.unwrap_or(band);
    let storm_color_is_overridden = settings.storm_color_srgb.is_some();
    let mut storm = settings.storm_color_srgb.unwrap_or(storm);
    if !storm_color_is_overridden {
        // Keep generated storms inside the planet's color family. Low-chroma
        // palettes stay nearly neutral; whimsy progressively widens both hue
        // and saturation instead of forcing every storm toward red.
        let family_color = interpolate_color(base, band, 0.5);
        let [family_hue, family_saturation, family_value] = srgb_to_hsv(family_color);
        let [storm_hue, storm_saturation, storm_value] = srgb_to_hsv(storm);
        let hue_delta = (storm_hue - family_hue + 0.5).rem_euclid(1.0) - 0.5;
        let hue_limit = 0.035 + whimsy * 0.465;
        let saturation_headroom = if family_saturation < 0.12 {
            // HSV hue is arbitrary near gray. Keep low-whimsy storms neutral
            // instead of allowing that unstable hue to produce a pink cast.
            0.025 + whimsy * 0.84
        } else {
            0.16 + whimsy * 0.84
        };
        let saturation_limit = (family_saturation + saturation_headroom).clamp(0.0, 1.0);
        let value = if family_saturation < 0.12 {
            family_value * random.range_f32(0.68, 0.86)
        } else {
            storm_value
        };
        storm = hsv_to_srgb(
            family_hue + hue_delta.clamp(-hue_limit, hue_limit),
            storm_saturation.min(saturation_limit),
            value.clamp(0.0, 1.0),
        );
    }
    // Preserve the former storm-ramp random draws above so band, wind and
    // palette traits remain stable; generated storm colors now start from the
    // planet's own base/band family instead of the irradiation-red ramp.
    let _legacy_storm_color = storm;
    let storm = if storm_color_is_overridden {
        settings.storm_color_srgb.unwrap_or(storm)
    } else {
        let family_storm = derive_gas_storm_color(base, band, whimsy);
        interpolate_color(family_storm, whimsical_palette.2, whimsy * 0.55)
    };
    let sampled_major_storm = random.range_f32(0.0, 1.0) < GAS_GIANT_MAJOR_STORM_PROBABILITY;
    let has_major_storm = sampled_major_storm || ensure_major_storm;
    // Fine-scale cloud turnover is a generated presentation trait layered over
    // the physical wind/radius rate; it does not change cloud_wind_speed_m_s.
    let cloud_fine_turnover_multiplier = random.range_f32(0.90, 1.45);
    let storm_colors_srgb = std::array::from_fn(|storm_index| {
        let major_storm = has_major_storm && storm_index == 0;
        let role = gas_storm_color_role(major_storm, whimsy, storm_color_is_overridden);
        let hue_offset = random.range_f32(-role.hue_range, role.hue_range);
        let saturation_scale = random.range_f32(role.saturation_min, role.saturation_max);
        let value_scale = random.range_f32(role.value_min, role.value_max);
        let storm_variant = reinforce_cool_major_storm(
            vary_gas_palette_color(storm, hue_offset, saturation_scale, value_scale),
            base,
            band,
            major_storm,
        );
        let band_blend = random.range_f32(role.band_blend_min, role.band_blend_max);
        interpolate_color(storm_variant, band, band_blend)
    });
    let band_palette_srgb = std::array::from_fn(|band_index| {
        // Even phase lanes are bright zones; odd lanes are darker belts. Each
        // remains within the generated base/band palette, with modest variation.
        let is_bright_zone = band_index % 2 == 0;
        let palette_blend = if is_bright_zone {
            random.range_f32(0.38, 0.76)
        } else {
            random.range_f32(0.04, 0.30)
        };
        let brightness = if is_bright_zone {
            random.range_f32(0.96, 1.05)
        } else {
            random.range_f32(0.92, 1.02)
        };
        let color = interpolate_color(base, band, palette_blend);
        std::array::from_fn(|channel| (color[channel] * brightness).clamp(0.0, 1.0))
    });
    let band_traits = std::array::from_fn(|_| {
        [
            random.range_f32(-0.12, 0.12),
            random.range_f32(0.72, 1.34),
            random.range_f32(0.68, 1.38),
            random.range_f32(0.94, 1.06),
        ]
    });
    let band_strength =
        (0.10 + irradiation_factor * 0.38 + random.range_f32(-0.025, 0.035)).clamp(0.07, 0.52);
    let turbulence_strength =
        (0.27 + irradiation_factor * 0.58 + random.range_f32(-0.10, 0.10)).clamp(0.18, 0.98);
    let storm_strength =
        (0.32 + irradiation_factor * 0.54 + random.range_f32(-0.10, 0.10)).clamp(0.20, 1.0);
    let cloud_relief_strength = 0.003 + irradiation_factor * 0.0035 + random.range_f32(0.0, 0.0015);
    let storm_count =
        (1 + (irradiation_factor * 2.0).round() as usize + (random.next_u64() % 2) as usize)
            .min(MAX_GAS_GIANT_STORMS);

    (
        AppearancePalette {
            profile: "irradiation-shaped-clouds",
            base,
            accent: band,
            bands: band_strength,
            craters: 0.0,
            noise: 0.12 + irradiation_factor * 0.18,
        },
        GasGiantTraits {
            storm_color_srgb: storm,
            storm_colors_srgb,
            has_major_storm,
            band_palette_srgb,
            band_traits,
            jet_speed_multipliers: [1.0; MAX_GAS_GIANT_BANDS],
            band_count: 7.0 + irradiation_factor * 1.5 + random.range_f32(-0.5, 0.5),
            turbulence_strength,
            storm_strength,
            cloud_relief_strength,
            cloud_wind_speed_m_s: 0.0,
            cloud_wind_shear: 0.0,
            cloud_fine_turnover_multiplier,
            storm_count,
            irradiation_factor,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn major_storm_color_role_is_stronger_than_ordinary_role() {
        let major = gas_storm_color_role(true, 0.0, true);
        let ordinary = gas_storm_color_role(false, 0.0, true);
        assert!(major.value_min > ordinary.value_max);
        assert!(major.saturation_min > ordinary.saturation_max);
        assert!(major.band_blend_max < ordinary.band_blend_max);
    }

    #[test]
    fn major_and_ordinary_colors_keep_the_existing_palette_draw_count() {
        let mut random = AppearanceRandom(42);
        let settings = GasGiantAppearanceSettings {
            storm_color_srgb: Some([0.125_49, 0.407_84, 0.419_61]),
            ..Default::default()
        };
        let (_, traits) = generate_gas_giant_palette(&mut random, 0.5, settings, true);
        let major_value = traits.storm_colors_srgb[0][0]
            .max(traits.storm_colors_srgb[0][1])
            .max(traits.storm_colors_srgb[0][2]);
        let ordinary_values = &traits.storm_colors_srgb[1..traits.storm_count];
        assert!(
            ordinary_values
                .iter()
                .all(|color| { color[0].max(color[1]).max(color[2]) < major_value })
        );
        assert_eq!(random.0, 3_026_716_864_276_998_658);
    }
}
