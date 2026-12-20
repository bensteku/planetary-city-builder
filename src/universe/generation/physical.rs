use super::super::model::{
    GRAVITATIONAL_CONSTANT, MAX_BODY_MASS_KG, MAX_BODY_RADIUS_M, MIN_BODY_RADIUS_M,
};
use super::GenerationError;

pub(super) fn mass_from_radius_and_density(radius_m: f64, density_kg_m3: f64) -> f64 {
    (4.0 / 3.0) * std::f64::consts::PI * radius_m.powi(3) * density_kg_m3
}

pub(super) fn radius_from_mass_and_density(mass_kg: f64, density_kg_m3: f64) -> f64 {
    (3.0 * mass_kg / (4.0 * std::f64::consts::PI * density_kg_m3)).cbrt()
}

pub(super) fn ensure_positive_finite(
    name: &'static str,
    value: f64,
) -> Result<(), GenerationError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(GenerationError::InvalidDerivedValue(name))
    }
}

pub(super) fn ensure_body_values(mass_kg: f64, radius_m: f64) -> Result<(), GenerationError> {
    if mass_kg.is_finite()
        && (0.0..=MAX_BODY_MASS_KG).contains(&mass_kg)
        && radius_m.is_finite()
        && (MIN_BODY_RADIUS_M..=MAX_BODY_RADIUS_M).contains(&radius_m)
        && (GRAVITATIONAL_CONSTANT * mass_kg / radius_m.powi(2)).is_finite()
        && GRAVITATIONAL_CONSTANT * mass_kg / radius_m.powi(2) > 0.0
    {
        Ok(())
    } else {
        Err(GenerationError::InvalidDerivedValue(
            "safe body mass/radius",
        ))
    }
}
