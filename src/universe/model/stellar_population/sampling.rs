mod classes;
mod validation;

use super::super::{LuminosityClass, StellarClassification};
use super::types::{
    StellarPhysicalConstraints, StellarPhysicalProperties, StellarPopulationError,
    StellarSampleQuantiles,
};

const INTERIOR_QUANTILE_EPSILON: f64 = 1.0e-12;
const STEFAN_BOLTZMANN_W_M2_K4: f64 = 5.670_374_419e-8;

/// Samples a physical tuple for a requested ordinary-star class without using RNG state.
///
/// Generation maps stable, versioned random draws to these quantiles. Luminosity is derived from
/// effective temperature and radius with Stefan-Boltzmann, so the tuple stays thermodynamically
/// coherent and is checked against the requested label before it is returned.
pub fn sample_class_conditioned_stellar_properties(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    sample_class_conditioned_stellar_properties_with_constraints(
        classification,
        quantiles,
        StellarPhysicalConstraints::default(),
    )
}

/// Samples within a class while intersecting optional hard mass and relative-scale constraints.
pub fn sample_class_conditioned_stellar_properties_with_constraints(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    classification.validate_for_generation()?;
    validate_quantile("subtype_position", quantiles.subtype_position)?;
    validate_quantile("mass_position", quantiles.mass_position)?;
    validate_quantile(
        "size_or_gravity_position",
        quantiles.size_or_gravity_position,
    )?;

    let properties = match classification.luminosity_class {
        LuminosityClass::MainSequence => {
            classes::sample_dwarf(classification, quantiles, constraints)?
        }
        LuminosityClass::Subgiant => {
            classes::sample_subgiant(classification, quantiles, constraints)?
        }
        LuminosityClass::Giant => classes::sample_giant(classification, quantiles, constraints)?,
        LuminosityClass::Supergiant | LuminosityClass::BrightGiant => {
            classes::sample_luminous(classification, quantiles, constraints)?
        }
    };
    validate_class_conditioned_stellar_properties(classification, properties)?;
    Ok(properties)
}

/// Returns whether the supplied constraints are satisfiable at five fixed temperature probes.
pub(crate) fn class_supports_constraints(
    classification: StellarClassification,
    constraints: StellarPhysicalConstraints,
) -> bool {
    [0.001, 0.25, 0.5, 0.75, 0.999]
        .into_iter()
        .all(|temperature_position| {
            sample_class_conditioned_stellar_properties_with_constraints(
                classification,
                StellarSampleQuantiles::new(temperature_position, 0.5, 0.5),
                constraints,
            )
            .is_ok()
        })
}

/// Validates a physical tuple against both the selected class support and derived MK-style label.
pub fn validate_class_conditioned_stellar_properties(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
) -> Result<(), StellarPopulationError> {
    validation::validate(expected, properties)
}

pub(super) fn intersect_range(
    name: &'static str,
    native: (f64, f64),
    constraint: Option<(f64, f64)>,
) -> Result<(f64, f64), StellarPopulationError> {
    let Some((minimum, maximum)) = constraint else {
        return Ok(native);
    };
    if !minimum.is_finite() || !maximum.is_finite() || minimum <= 0.0 || minimum > maximum {
        return Err(StellarPopulationError::InvalidPhysicalProperty(name));
    }
    let intersection = (native.0.max(minimum), native.1.min(maximum));
    if intersection.0 <= intersection.1 {
        Ok(intersection)
    } else {
        Err(StellarPopulationError::OutsideClassSupport(name))
    }
}

pub(super) fn intersect_radius_constraints(
    native_radius_scale: (f64, f64),
    constraints: StellarPhysicalConstraints,
) -> Result<(f64, f64), StellarPopulationError> {
    let with_radius = intersect_range(
        "radius_multiplier",
        native_radius_scale,
        constraints.radius_multiplier,
    )?;
    let luminosity_as_radius_scale = constraints
        .luminosity_multiplier
        .map(|range| (range.0.sqrt(), range.1.sqrt()));
    intersect_range(
        "luminosity_multiplier",
        with_radius,
        luminosity_as_radius_scale,
    )
}

pub(super) fn properties_from_temperature_radius(
    mass_kg: f64,
    radius_m: f64,
    temperature_k: f64,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let luminosity_w = 4.0
        * std::f64::consts::PI
        * STEFAN_BOLTZMANN_W_M2_K4
        * radius_m.powi(2)
        * temperature_k.powi(4);
    let properties = StellarPhysicalProperties {
        mass_kg,
        radius_m,
        luminosity_w,
    };
    ensure_positive_finite("mass_kg", properties.mass_kg)?;
    ensure_positive_finite("radius_m", properties.radius_m)?;
    ensure_positive_finite("luminosity_w", properties.luminosity_w)?;
    Ok(properties)
}

pub(super) fn log_surface_gravity_cgs(mass_kg: f64, radius_m: f64) -> f64 {
    (super::super::GRAVITATIONAL_CONSTANT.ln() + mass_kg.ln() - 2.0 * radius_m.ln()
        + 100.0_f64.ln())
        / 10.0_f64.ln()
}

pub(super) fn ensure_positive_finite(
    name: &'static str,
    value: f64,
) -> Result<(), StellarPopulationError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(StellarPopulationError::InvalidPhysicalProperty(name))
    }
}

pub(super) fn require_range(
    name: &'static str,
    value: f64,
    range: (f64, f64),
) -> Result<(), StellarPopulationError> {
    if value.is_finite() && range.0 <= value && value <= range.1 {
        Ok(())
    } else {
        Err(StellarPopulationError::OutsideClassSupport(name))
    }
}

pub(super) fn sample_range(range: (f64, f64), quantile: f64) -> f64 {
    range.0 + (range.1 - range.0) * interior_quantile(quantile)
}

pub(super) fn validate_quantile(
    name: &'static str,
    value: f64,
) -> Result<(), StellarPopulationError> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(StellarPopulationError::InvalidQuantile(name))
    }
}

fn interior_quantile(quantile: f64) -> f64 {
    quantile.clamp(INTERIOR_QUANTILE_EPSILON, 1.0 - INTERIOR_QUANTILE_EPSILON)
}
