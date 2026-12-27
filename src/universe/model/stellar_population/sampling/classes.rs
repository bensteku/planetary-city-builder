use super::super::super::stellar_reference::{
    class_temperature_bounds, dwarf_mass_radius_at_temperature, giant_radius_reference,
    giant_radius_support, giant_temperature_bounds,
};
use super::super::super::{
    GRAVITATIONAL_CONSTANT, LuminosityClass, SOLAR_MASS_KG, SOLAR_RADIUS_M, SpectralClass,
    StellarClassification, StellarPopulationError,
};
use super::super::types::{
    StellarPhysicalConstraints, StellarPhysicalProperties, StellarSampleQuantiles,
};
use super::{
    intersect_radius_constraints, intersect_range, properties_from_temperature_radius, sample_range,
};

const DWARF_MASS_SCATTER: (f64, f64) = (0.985, 1.015);
const DWARF_RADIUS_SCATTER: (f64, f64) = (0.99, 1.01);
const GIANT_MASS_SOLAR: (f64, f64) = (0.8, 2.5);
const SOLAR_TEMPERATURE_K: f64 = 5_772.0;
const SOLAR_SURFACE_LOG_G_CGS: f64 = 4.438;

pub(super) fn sample_dwarf(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let (lower_k, upper_k) =
        class_temperature_bounds(classification.spectral_type, LuminosityClass::MainSequence)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let (base_mass_solar, base_radius_solar) = dwarf_mass_radius_at_temperature(temperature_k)
        .ok_or(StellarPopulationError::OutsideClassSupport("mass_solar"))?;
    let mass_scale = intersect_range(
        "mass_kg",
        DWARF_MASS_SCATTER,
        constraints.mass_kg.map(|range| {
            (
                range.0 / (base_mass_solar * SOLAR_MASS_KG),
                range.1 / (base_mass_solar * SOLAR_MASS_KG),
            )
        }),
    )?;
    let radius_scale = intersect_radius_constraints(DWARF_RADIUS_SCATTER, constraints)?;
    let mass_solar = base_mass_solar * sample_range(mass_scale, quantiles.mass_position);
    let radius_solar =
        base_radius_solar * sample_range(radius_scale, quantiles.size_or_gravity_position);
    properties_from_temperature_radius(
        mass_solar * SOLAR_MASS_KG,
        radius_solar * SOLAR_RADIUS_M,
        temperature_k,
    )
}

pub(super) fn sample_subgiant(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let (lower_k, upper_k) =
        class_temperature_bounds(classification.spectral_type, LuminosityClass::Subgiant)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let mass_range_solar = constrained_mass_range(
        subgiant_mass_range(classification.spectral_type.class),
        constraints,
    )?;
    let mass_solar = sample_range(mass_range_solar, quantiles.mass_position);
    let (log_g_range, radius_scale_range) = if is_hot(classification.spectral_type.class) {
        ((3.83, 3.87), (0.97, 1.03))
    } else {
        ((3.35, 3.85), (0.90, 1.10))
    };
    let radius_scale = intersect_radius_constraints(radius_scale_range, constraints)?;
    let log_g_cgs = sample_range(log_g_range, 1.0 - quantiles.size_or_gravity_position);
    let gravity_m_s2 = 10.0_f64.powf(log_g_cgs) / 100.0;
    let radius_m = (GRAVITATIONAL_CONSTANT * mass_solar * SOLAR_MASS_KG / gravity_m_s2).sqrt()
        * sample_range(radius_scale, quantiles.size_or_gravity_position);
    properties_from_temperature_radius(mass_solar * SOLAR_MASS_KG, radius_m, temperature_k)
}

pub(super) fn sample_giant(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    if is_hot(classification.spectral_type.class) {
        return sample_hot_giant(classification, quantiles, constraints);
    }
    if matches!(
        classification.spectral_type.class,
        SpectralClass::A | SpectralClass::F | SpectralClass::G
    ) {
        return sample_cool_evolved(classification, quantiles, constraints);
    }

    let (lower_k, upper_k) = giant_temperature_bounds(classification.spectral_type)
        .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let (radius_min, radius_max) = giant_radius_support(classification.spectral_type)
        .ok_or(StellarPopulationError::OutsideClassSupport("radius_solar"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let mass_range_solar = constrained_mass_range(GIANT_MASS_SOLAR, constraints)?;
    let mass_solar = sample_range(mass_range_solar, quantiles.mass_position);
    let (radius_mean, _) = giant_radius_reference(classification.spectral_type)
        .ok_or(StellarPopulationError::OutsideClassSupport("radius_solar"))?;
    let native_radius_scale = (radius_min / radius_mean, radius_max / radius_mean);
    let radius_scale = intersect_radius_constraints(native_radius_scale, constraints)?;
    let radius_solar = radius_mean * sample_range(radius_scale, quantiles.size_or_gravity_position);
    properties_from_temperature_radius(
        mass_solar * SOLAR_MASS_KG,
        radius_solar * SOLAR_RADIUS_M,
        temperature_k,
    )
}

fn sample_hot_giant(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let (lower_k, upper_k) =
        class_temperature_bounds(classification.spectral_type, LuminosityClass::Giant)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let mass_range_solar = constrained_mass_range(
        evolved_mass_range(classification.spectral_type.class, LuminosityClass::Giant),
        constraints,
    )?;
    let mass_solar = sample_range(mass_range_solar, quantiles.mass_position);
    let log_g_cgs = sample_range((3.72, 3.78), quantiles.size_or_gravity_position);
    let gravity_m_s2 = 10.0_f64.powf(log_g_cgs) / 100.0;
    let radius_scale = intersect_radius_constraints((0.98, 1.02), constraints)?;
    let radius_m = (GRAVITATIONAL_CONSTANT * mass_solar * SOLAR_MASS_KG / gravity_m_s2).sqrt()
        * sample_range(radius_scale, 1.0 - quantiles.size_or_gravity_position);
    properties_from_temperature_radius(mass_solar * SOLAR_MASS_KG, radius_m, temperature_k)
}

pub(super) fn sample_luminous(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    if is_hot(classification.spectral_type.class) {
        return sample_hot_evolved(classification, quantiles, constraints);
    }
    sample_cool_evolved(classification, quantiles, constraints)
}

fn sample_hot_evolved(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let (lower_k, upper_k) = class_temperature_bounds(
        classification.spectral_type,
        classification.luminosity_class,
    )
    .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let mass_range_solar = constrained_mass_range(
        evolved_mass_range(
            classification.spectral_type.class,
            classification.luminosity_class,
        ),
        constraints,
    )?;
    let mass_solar = sample_range(mass_range_solar, quantiles.mass_position);
    let log_g_range = match classification.luminosity_class {
        LuminosityClass::Subgiant => (3.83, 3.87),
        LuminosityClass::BrightGiant => (3.57, 3.68),
        LuminosityClass::Supergiant => (3.18, 3.50),
        LuminosityClass::MainSequence | LuminosityClass::Giant => {
            return Err(StellarPopulationError::OutsideClassSupport("log_g_cgs"));
        }
    };
    let log_g_cgs = sample_range(log_g_range, quantiles.size_or_gravity_position);
    let gravity_m_s2 = 10.0_f64.powf(log_g_cgs) / 100.0;
    let native_radius_scale = (0.98, 1.02);
    let radius_scale = intersect_radius_constraints(native_radius_scale, constraints)?;
    let radius_m = (GRAVITATIONAL_CONSTANT * mass_solar * SOLAR_MASS_KG / gravity_m_s2).sqrt()
        * sample_range(radius_scale, 1.0 - quantiles.size_or_gravity_position);
    properties_from_temperature_radius(mass_solar * SOLAR_MASS_KG, radius_m, temperature_k)
}

fn sample_cool_evolved(
    classification: StellarClassification,
    quantiles: StellarSampleQuantiles,
    constraints: StellarPhysicalConstraints,
) -> Result<StellarPhysicalProperties, StellarPopulationError> {
    let luminosity_class = classification.luminosity_class;
    let (lower_k, upper_k) =
        class_temperature_bounds(classification.spectral_type, luminosity_class)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let temperature_k = sample_range((lower_k, upper_k), quantiles.subtype_position);
    let mass_range_solar = constrained_mass_range(
        evolved_mass_range(classification.spectral_type.class, luminosity_class),
        constraints,
    )?;
    let mass_solar = sample_range(mass_range_solar, quantiles.mass_position);
    let (luminosity_min_solar, luminosity_max_solar): (f64, f64) = match luminosity_class {
        LuminosityClass::Giant => (100.0, 1_900.0),
        LuminosityClass::BrightGiant => (2_100.0, 9_500.0),
        LuminosityClass::Supergiant => (11_000.0, 1_000_000.0),
        LuminosityClass::MainSequence | LuminosityClass::Subgiant => {
            return Err(StellarPopulationError::OutsideClassSupport(
                "luminosity_solar",
            ));
        }
    };
    let temperature_scale = (temperature_k / SOLAR_TEMPERATURE_K).powi(4);
    let gravity_radius_min_solar =
        (mass_solar * 10.0_f64.powf(SOLAR_SURFACE_LOG_G_CGS - 3.0)).sqrt();
    let gravity_luminosity_min = gravity_radius_min_solar.powi(2) * temperature_scale;
    let luminosity_min_solar = luminosity_min_solar.max(gravity_luminosity_min * 1.02);
    if luminosity_min_solar >= luminosity_max_solar {
        return Err(StellarPopulationError::OutsideClassSupport(
            "luminosity_solar",
        ));
    }

    let reference_luminosity_solar = (luminosity_min_solar * luminosity_max_solar).sqrt();
    let reference_radius_solar = (reference_luminosity_solar / temperature_scale).sqrt();
    let native_radius_scale = (
        (luminosity_min_solar / reference_luminosity_solar).sqrt(),
        (luminosity_max_solar / reference_luminosity_solar).sqrt(),
    );
    let radius_scale = intersect_radius_constraints(native_radius_scale, constraints)?;
    let radius_solar =
        reference_radius_solar * sample_range(radius_scale, quantiles.size_or_gravity_position);
    properties_from_temperature_radius(
        mass_solar * SOLAR_MASS_KG,
        radius_solar * SOLAR_RADIUS_M,
        temperature_k,
    )
}

fn constrained_mass_range(
    native: (f64, f64),
    constraints: StellarPhysicalConstraints,
) -> Result<(f64, f64), StellarPopulationError> {
    intersect_range(
        "mass_kg",
        native,
        constraints
            .mass_kg
            .map(|range| (range.0 / SOLAR_MASS_KG, range.1 / SOLAR_MASS_KG)),
    )
}

pub(super) fn subgiant_mass_range(spectral_class: SpectralClass) -> (f64, f64) {
    match spectral_class {
        SpectralClass::O => (18.0, 100.0),
        SpectralClass::B => (3.0, 25.0),
        SpectralClass::A => (1.6, 3.2),
        SpectralClass::F => (1.1, 2.5),
        SpectralClass::G => (0.85, 2.0),
        SpectralClass::K => (0.75, 1.7),
        SpectralClass::M => (0.75, 1.25),
    }
}

pub(super) fn evolved_mass_range(
    spectral_class: SpectralClass,
    luminosity_class: LuminosityClass,
) -> (f64, f64) {
    match (spectral_class, luminosity_class) {
        (SpectralClass::O, LuminosityClass::Giant) => (20.0, 80.0),
        (SpectralClass::B, LuminosityClass::Giant) => (8.0, 40.0),
        (SpectralClass::O, LuminosityClass::BrightGiant) => (18.0, 100.0),
        (SpectralClass::B, LuminosityClass::BrightGiant) => (5.0, 40.0),
        (SpectralClass::A, LuminosityClass::BrightGiant) => (2.5, 12.0),
        (SpectralClass::F, LuminosityClass::BrightGiant) => (2.0, 12.0),
        (SpectralClass::G, LuminosityClass::BrightGiant) => (1.5, 12.0),
        (SpectralClass::K | SpectralClass::M, LuminosityClass::BrightGiant) => (0.8, 20.0),
        (SpectralClass::O, LuminosityClass::Supergiant) => (18.0, 120.0),
        (SpectralClass::B, LuminosityClass::Supergiant) => (5.0, 60.0),
        (SpectralClass::A | SpectralClass::F, LuminosityClass::Supergiant) => (3.0, 25.0),
        (SpectralClass::G, LuminosityClass::Supergiant) => (2.0, 25.0),
        (SpectralClass::K | SpectralClass::M, LuminosityClass::Supergiant) => (6.0, 30.0),
        (SpectralClass::A | SpectralClass::F | SpectralClass::G, LuminosityClass::Giant) => {
            (1.0, 3.0)
        }
        _ => GIANT_MASS_SOLAR,
    }
}

pub(super) fn is_hot(spectral_class: SpectralClass) -> bool {
    matches!(spectral_class, SpectralClass::O | SpectralClass::B)
}
