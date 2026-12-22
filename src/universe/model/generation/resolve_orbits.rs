use super::config::ValueRange;
use super::orbit_settings::{PlanetaryOrbitGenerationSettings, StellarOrbitGenerationSettings};
use super::profiles::ProfileTendencies;

pub(super) fn blend_stellar_orbit_settings(
    profiles: [ProfileTendencies; 4],
    weights: [f64; 4],
) -> StellarOrbitGenerationSettings {
    let blend_range = |select: fn(&StellarOrbitGenerationSettings) -> ValueRange| {
        let ranges = profiles.map(|profile| select(&profile.stellar_orbits));
        let min = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.min)
            .sum();
        let max = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.max)
            .sum();
        ValueRange::new(min, max)
    };
    let blend_scalar = |select: fn(&StellarOrbitGenerationSettings) -> f64| {
        weights
            .iter()
            .zip(profiles.iter())
            .map(|(weight, profile)| weight * select(&profile.stellar_orbits))
            .sum()
    };
    let blend_log_scalar = |select: fn(&StellarOrbitGenerationSettings) -> f64| {
        weights
            .iter()
            .zip(profiles.iter())
            .map(|(weight, profile)| weight * select(&profile.stellar_orbits).ln())
            .sum::<f64>()
            .exp()
    };
    StellarOrbitGenerationSettings {
        binary_eccentricity: blend_range(|settings| settings.binary_eccentricity),
        outer_companion_eccentricity: blend_range(|settings| settings.outer_companion_eccentricity),
        inclination_rad: blend_range(|settings| settings.inclination_rad),
        short_period_eccentricity_max: blend_scalar(|settings| {
            settings.short_period_eccentricity_max
        }),
        circularization_period_days: blend_log_scalar(|settings| {
            settings.circularization_period_days
        }),
        full_eccentricity_period_days: blend_log_scalar(|settings| {
            settings.full_eccentricity_period_days
        }),
        eccentricity_power: blend_scalar(|settings| settings.eccentricity_power),
        semi_major_axis_log10_std_dev_dex: blend_scalar(|settings| {
            settings.semi_major_axis_log10_std_dev_dex
        }),
        hierarchy_safety_factor: blend_scalar(|settings| settings.hierarchy_safety_factor),
    }
}

pub(super) fn blend_planetary_orbit_settings(
    profiles: [ProfileTendencies; 4],
    weights: [f64; 4],
) -> PlanetaryOrbitGenerationSettings {
    let blend_linear_range = |select: fn(&PlanetaryOrbitGenerationSettings) -> ValueRange| {
        let ranges = profiles.map(|profile| select(&profile.planetary_orbits));
        let min = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.min)
            .sum();
        let max = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.max)
            .sum();
        ValueRange::new(min, max)
    };
    let blend_log_range = |select: fn(&PlanetaryOrbitGenerationSettings) -> ValueRange| {
        let ranges = profiles.map(|profile| select(&profile.planetary_orbits));
        let min_log = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.min.ln())
            .sum::<f64>();
        let max_log = weights
            .iter()
            .zip(ranges.iter())
            .map(|(weight, range)| weight * range.max.ln())
            .sum::<f64>();
        ValueRange::new(min_log.exp(), max_log.exp())
    };
    let blend_scalar = |select: fn(&PlanetaryOrbitGenerationSettings) -> f64| {
        weights
            .iter()
            .zip(profiles.iter())
            .map(|(weight, profile)| weight * select(&profile.planetary_orbits))
            .sum()
    };
    PlanetaryOrbitGenerationSettings {
        circumstellar_probability: blend_scalar(|settings| settings.circumstellar_probability),
        circumstellar_semi_major_axis_m: blend_log_range(|settings| {
            settings.circumstellar_semi_major_axis_m
        }),
        stability_margin: blend_scalar(|settings| settings.stability_margin),
        orbital_plane_tilt_rad: blend_linear_range(|settings| settings.orbital_plane_tilt_rad),
    }
}
