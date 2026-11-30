use super::config::{CountRange, GasGiantAppearanceSettings, GenerationConfigError, ValueRange};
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
