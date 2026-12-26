use bevy::color::ColorToComponents;
use bevy::prelude::Color;

use crate::universe::{HabitabilityScreenSettings, ValueRange};

const WEAK_GREEN_SRGB: [f32; 3] = [0.55, 0.70, 0.55];
const STRONG_GREEN_SRGB: [f32; 3] = [0.02, 0.60, 0.06];
const MARGIN_YELLOW_SRGB: [f32; 3] = [1.0, 0.76, 0.12];
const MARGIN_RED_SRGB: [f32; 3] = [0.92, 0.08, 0.045];
const GREEN_ALPHA_MIN: f32 = 0.54;
const GREEN_ALPHA_MAX: f32 = 0.94;
pub(super) const MARGIN_ALPHA_MIN: f32 = 0.045;
const MARGIN_ALPHA_MAX: f32 = 0.68;
pub(super) const MIN_LOG_FLUX_SPAN: f64 = 0.25;
pub(super) const FLUX_MARGIN_FADE_SPAN: f64 = 0.15;
pub(super) const STABILITY_MARGIN_FADE_SPAN: f64 = 1.0;

/// Colors in-band flux green, with stronger saturation and opacity near the band midpoint.
/// Flux is in Earth-equivalent units; the returned color channels are linear RGBA values.
pub(super) fn green_color(
    flux_earth: f64,
    settings: HabitabilityScreenSettings,
) -> Option<[f32; 4]> {
    let strength = green_strength(flux_earth, settings)?;
    let rgb = mix_srgb(WEAK_GREEN_SRGB, STRONG_GREEN_SRGB, smoothstep(strength));
    let alpha = GREEN_ALPHA_MIN + (GREEN_ALPHA_MAX - GREEN_ALPHA_MIN) * strength as f32;
    Some([rgb[0], rgb[1], rgb[2], alpha])
}

/// Colors stable cells outside the flux band yellow, fading with logarithmic flux distance.
pub(super) fn yellow_color(
    flux_earth: f64,
    settings: HabitabilityScreenSettings,
) -> Option<[f32; 4]> {
    let distance = flux_margin_log_distance(flux_earth, settings)?;
    let band_span = (settings.max_mean_flux_earth.ln_1p() - settings.min_mean_flux_earth.ln_1p())
        .max(MIN_LOG_FLUX_SPAN);
    let fade_distance = band_span * FLUX_MARGIN_FADE_SPAN;
    let alpha = margin_alpha(distance, fade_distance);
    let rgb = to_linear(MARGIN_YELLOW_SRGB);
    Some([rgb[0], rgb[1], rgb[2], alpha])
}

/// Colors flux-qualified but unstable cells red, fading with distance from the stable annulus.
/// Radii and cell width are all physical metres in the family plane.
pub(super) fn red_color(
    radius_m: f64,
    stable_range_m: ValueRange,
    cell_width_m: f64,
) -> Option<[f32; 4]> {
    if !radius_m.is_finite()
        || !stable_range_m.min.is_finite()
        || !stable_range_m.max.is_finite()
        || stable_range_m.min < 0.0
        || stable_range_m.max < stable_range_m.min
        || !cell_width_m.is_finite()
        || cell_width_m <= 0.0
    {
        return None;
    }
    let distance = if radius_m < stable_range_m.min {
        stable_range_m.min - radius_m
    } else if radius_m > stable_range_m.max {
        radius_m - stable_range_m.max
    } else {
        0.0
    };
    let fade_distance =
        ((stable_range_m.max - stable_range_m.min) * STABILITY_MARGIN_FADE_SPAN).max(cell_width_m);
    let alpha = margin_alpha(distance, fade_distance);
    let rgb = to_linear(MARGIN_RED_SRGB);
    Some([rgb[0], rgb[1], rgb[2], alpha])
}

fn green_strength(flux_earth: f64, settings: HabitabilityScreenSettings) -> Option<f64> {
    if !flux_earth.is_finite() || flux_earth < 0.0 {
        return None;
    }
    let minimum = settings.min_mean_flux_earth.ln_1p();
    let maximum = settings.max_mean_flux_earth.ln_1p();
    let span = maximum - minimum;
    if span <= 0.0 {
        return Some(1.0);
    }
    let position = ((flux_earth.ln_1p() - minimum) / span).clamp(0.0, 1.0);
    Some((1.0 - (2.0 * position - 1.0).abs()).clamp(0.0, 1.0))
}

fn flux_margin_log_distance(flux_earth: f64, settings: HabitabilityScreenSettings) -> Option<f64> {
    if !flux_earth.is_finite() || flux_earth < 0.0 {
        return None;
    }
    let flux = flux_earth.ln_1p();
    let minimum = settings.min_mean_flux_earth.ln_1p();
    let maximum = settings.max_mean_flux_earth.ln_1p();
    Some(if flux < minimum {
        minimum - flux
    } else if flux > maximum {
        flux - maximum
    } else {
        0.0
    })
}

fn margin_alpha(distance: f64, fade_distance: f64) -> f32 {
    let proximity = (-distance / fade_distance).exp() as f32;
    MARGIN_ALPHA_MIN + (MARGIN_ALPHA_MAX - MARGIN_ALPHA_MIN) * proximity
}

fn mix_srgb(first_srgb: [f32; 3], second_srgb: [f32; 3], amount: f64) -> [f32; 3] {
    let first = to_linear(first_srgb);
    let second = to_linear(second_srgb);
    let amount = amount as f32;
    [
        first[0] + (second[0] - first[0]) * amount,
        first[1] + (second[1] - first[1]) * amount,
        first[2] + (second[2] - first[2]) * amount,
    ]
}

fn to_linear(srgb: [f32; 3]) -> [f32; 3] {
    Color::srgb(srgb[0], srgb[1], srgb[2])
        .to_linear()
        .to_f32_array()[..3]
        .try_into()
        .expect("RGB conversion always returns three channels")
}

fn smoothstep(value: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn green_strength_peaks_at_band_midpoint_without_leaving_green() {
        let settings = HabitabilityScreenSettings::default();
        let lower = green_color(settings.min_mean_flux_earth, settings).unwrap();
        let upper = green_color(settings.max_mean_flux_earth, settings).unwrap();
        let midpoint_flux =
            ((1.0 + settings.min_mean_flux_earth) * (1.0 + settings.max_mean_flux_earth)).sqrt()
                - 1.0;
        let midpoint = green_color(midpoint_flux, settings).unwrap();

        assert!(lower[1] > lower[0]);
        assert!(upper[1] > upper[0]);
        assert!(midpoint[1] > midpoint[0]);
        assert!(midpoint[3] > lower[3]);
        assert!(midpoint[3] > upper[3]);
        assert!(midpoint[1] - midpoint[0] > lower[1] - lower[0]);
    }

    #[test]
    fn yellow_flux_margin_fades_smoothly_away_from_band_thresholds() {
        let settings = HabitabilityScreenSettings::default();
        let at_threshold = yellow_color(settings.min_mean_flux_earth, settings).unwrap();
        let outside_band = yellow_color(0.0, settings).unwrap();
        let distant = yellow_color(100.0, settings).unwrap();

        assert!(at_threshold[0] > at_threshold[1]);
        assert!(at_threshold[3] > outside_band[3]);
        assert!(outside_band[3] > distant[3]);
        assert!(outside_band[3] < 0.25);
        assert_eq!(distant[3], MARGIN_ALPHA_MIN);
    }

    #[test]
    fn red_stability_margin_fades_with_physical_distance_from_the_annulus() {
        let range = ValueRange::new(1.0, 10.0);
        let near = red_color(11.0, range, 0.5).unwrap();
        let far = red_color(30.0, range, 0.5).unwrap();
        let at_boundary = red_color(10.0, range, 0.5).unwrap();

        assert!(at_boundary[3] > near[3]);
        assert!(near[3] > far[3]);
        assert!(far[3] < 0.2);
        assert!(far[0] > far[1]);
    }

    #[test]
    fn invalid_flux_and_stability_inputs_are_rejected() {
        let settings = HabitabilityScreenSettings::default();
        assert_eq!(green_color(f64::NAN, settings), None);
        assert_eq!(yellow_color(-1.0, settings), None);
        assert_eq!(red_color(f64::NAN, ValueRange::new(1.0, 2.0), 0.5), None);
        assert_eq!(red_color(1.0, ValueRange::new(2.0, 1.0), 0.5), None);
    }
}
