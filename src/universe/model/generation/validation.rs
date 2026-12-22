use super::super::constants::MAX_GENERATED_DENSITY_KG_M3;
use super::config::{CountRange, GasGiantAppearanceSettings, GenerationConfigError, ValueRange};
use super::major_moons::MajorMoonGenerationSettings;
use super::orbit_settings::{PlanetaryOrbitGenerationSettings, StellarOrbitGenerationSettings};
pub(super) fn validate_count(
    name: &'static str,
    range: CountRange,
    limit: u8,
) -> Result<(), GenerationConfigError> {
    if range.min > range.max {
        return Err(GenerationConfigError::InvalidCountRange {
            name,
            min: range.min,
            max: range.max,
        });
    }
    if range.max > limit {
        return Err(GenerationConfigError::CountExceedsLimit {
            name,
            value: range.max,
            limit,
        });
    }
    Ok(())
}

pub(super) fn validate_value_range(
    name: &'static str,
    range: ValueRange,
) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min <= 0.0
        || range.min > range.max
        || !(range.max - range.min).is_finite()
    {
        return Err(GenerationConfigError::InvalidValueRange { name });
    }
    Ok(())
}

pub(super) fn validate_range_bounds(
    name: &'static str,
    range: ValueRange,
    minimum: f64,
    maximum: f64,
) -> Result<(), GenerationConfigError> {
    if range.min < minimum || range.max > maximum {
        return Err(GenerationConfigError::InvalidValueRange { name });
    }
    Ok(())
}

pub(super) fn validate_probability(
    name: &'static str,
    probability: f64,
) -> Result<(), GenerationConfigError> {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(GenerationConfigError::InvalidProbability { name });
    }
    Ok(())
}

pub(super) fn validate_gas_giant_appearance(
    settings: GasGiantAppearanceSettings,
) -> Result<(), GenerationConfigError> {
    if !settings.whimsy.is_finite() || !(0.0..=1.0).contains(&settings.whimsy) {
        return Err(GenerationConfigError::InvalidAppearanceSetting { name: "whimsy" });
    }
    if let Some(probability) = settings.marbled_style_probability {
        validate_probability("marbled_style_probability", probability)?;
    }

    for (name, color) in [
        ("base color", settings.base_color_srgb),
        ("band color", settings.band_color_srgb),
        ("storm color", settings.storm_color_srgb),
    ] {
        if color.is_some_and(|color| {
            color
                .iter()
                .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
        }) {
            return Err(GenerationConfigError::InvalidAppearanceSetting { name });
        }
    }

    Ok(())
}

pub(super) fn validate_major_moon_settings(
    settings: MajorMoonGenerationSettings,
) -> Result<(), GenerationConfigError> {
    for (name, probability) in [
        (
            "rocky host occurrence probability",
            settings.rocky_host_occurrence_probability,
        ),
        (
            "gas-giant host occurrence probability",
            settings.gas_giant_host_occurrence_probability,
        ),
        ("icy moon probability", settings.icy_moon_probability),
    ] {
        validate_probability(name, probability)
            .map_err(|_| GenerationConfigError::InvalidMajorMoonSetting { name })?;
    }
    for (name, range) in [
        ("rocky budget fraction", settings.rocky_mass_budget_fraction),
        (
            "gas-giant budget fraction",
            settings.gas_giant_mass_budget_fraction,
        ),
        ("rocky moon mass", settings.rocky_moon_mass_kg),
        ("gas-giant moon mass", settings.gas_giant_moon_mass_kg),
        ("icy moon density", settings.icy_density_kg_m3),
        ("rocky moon density", settings.rocky_density_kg_m3),
    ] {
        validate_value_range(name, range)
            .map_err(|_| GenerationConfigError::InvalidMajorMoonSetting { name })?;
    }
    for (name, range, minimum, maximum) in [
        (
            "rocky budget fraction",
            settings.rocky_mass_budget_fraction,
            1.0e-8,
            0.1,
        ),
        (
            "gas-giant budget fraction",
            settings.gas_giant_mass_budget_fraction,
            1.0e-8,
            1.0e-2,
        ),
        (
            "rocky moon mass",
            settings.rocky_moon_mass_kg,
            1.0e18,
            1.0e25,
        ),
        (
            "gas-giant moon mass",
            settings.gas_giant_moon_mass_kg,
            1.0e18,
            1.0e25,
        ),
        (
            "icy moon density",
            settings.icy_density_kg_m3,
            500.0,
            MAX_GENERATED_DENSITY_KG_M3,
        ),
        (
            "rocky moon density",
            settings.rocky_density_kg_m3,
            500.0,
            MAX_GENERATED_DENSITY_KG_M3,
        ),
    ] {
        if range.min < minimum || range.max > maximum {
            return Err(GenerationConfigError::InvalidMajorMoonSetting { name });
        }
    }
    if settings.icy_density_kg_m3.max >= settings.rocky_density_kg_m3.min {
        return Err(GenerationConfigError::InvalidMajorMoonSetting {
            name: "material-conditioned density ranges",
        });
    }
    Ok(())
}

pub(super) fn validate_eccentricity_range(
    name: &'static str,
    range: ValueRange,
) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min < 0.0
        || range.min > range.max
        || range.max >= 1.0
    {
        return Err(GenerationConfigError::InvalidEccentricityRange { name });
    }
    Ok(())
}

pub(super) fn validate_inclination_range(range: ValueRange) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min < 0.0
        || range.min > range.max
        || range.max > std::f64::consts::PI
    {
        return Err(GenerationConfigError::InvalidInclinationRange);
    }
    Ok(())
}

pub(super) fn validate_stellar_orbit_settings(
    settings: StellarOrbitGenerationSettings,
) -> Result<(), GenerationConfigError> {
    validate_eccentricity_range("stellar binary", settings.binary_eccentricity).map_err(|_| {
        GenerationConfigError::InvalidStellarOrbitSetting {
            name: "binary_eccentricity",
        }
    })?;
    validate_eccentricity_range(
        "outer stellar companion",
        settings.outer_companion_eccentricity,
    )
    .map_err(|_| GenerationConfigError::InvalidStellarOrbitSetting {
        name: "outer_companion_eccentricity",
    })?;
    if settings.binary_eccentricity.max > 0.7 || settings.outer_companion_eccentricity.max > 0.7 {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "eccentricity_support",
        });
    }
    validate_inclination_range(settings.inclination_rad).map_err(|_| {
        GenerationConfigError::InvalidStellarOrbitSetting {
            name: "inclination_rad",
        }
    })?;
    if !settings.short_period_eccentricity_max.is_finite()
        || !(0.0..=0.7).contains(&settings.short_period_eccentricity_max)
        || settings.short_period_eccentricity_max < settings.binary_eccentricity.min
        || settings.short_period_eccentricity_max < settings.outer_companion_eccentricity.min
    {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "short_period_eccentricity_max",
        });
    }
    if !settings.circularization_period_days.is_finite()
        || settings.circularization_period_days <= 0.0
        || !settings.full_eccentricity_period_days.is_finite()
        || settings.full_eccentricity_period_days <= settings.circularization_period_days
    {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "eccentricity_period_thresholds",
        });
    }
    if !settings.eccentricity_power.is_finite()
        || !(0.0..=2.0).contains(&settings.eccentricity_power)
    {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "eccentricity_power",
        });
    }
    if !settings.semi_major_axis_log10_std_dev_dex.is_finite()
        || !(0.0..=5.0).contains(&settings.semi_major_axis_log10_std_dev_dex)
    {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "semi_major_axis_log10_std_dev_dex",
        });
    }
    if !settings.hierarchy_safety_factor.is_finite()
        || !(1.0..=5.0).contains(&settings.hierarchy_safety_factor)
    {
        return Err(GenerationConfigError::InvalidStellarOrbitSetting {
            name: "hierarchy_safety_factor",
        });
    }
    Ok(())
}

pub(super) fn validate_planetary_orbit_settings(
    settings: PlanetaryOrbitGenerationSettings,
) -> Result<(), GenerationConfigError> {
    validate_probability(
        "circumstellar planet architecture",
        settings.circumstellar_probability,
    )
    .map_err(|_| GenerationConfigError::InvalidPlanetaryOrbitSetting {
        name: "circumstellar_probability",
    })?;
    validate_value_range(
        "circumstellar planet orbit",
        settings.circumstellar_semi_major_axis_m,
    )
    .map_err(|_| GenerationConfigError::InvalidPlanetaryOrbitSetting {
        name: "circumstellar_semi_major_axis_m",
    })?;
    if !settings.stability_margin.is_finite() || !(0.0..=0.5).contains(&settings.stability_margin) {
        return Err(GenerationConfigError::InvalidPlanetaryOrbitSetting {
            name: "stability_margin",
        });
    }
    validate_inclination_range(settings.orbital_plane_tilt_rad).map_err(|_| {
        GenerationConfigError::InvalidPlanetaryOrbitSetting {
            name: "orbital_plane_tilt_rad",
        }
    })?;
    Ok(())
}
