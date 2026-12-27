use super::super::super::stellar_reference::{
    class_temperature_bounds, dwarf_mass_radius_at_temperature, giant_radius_support,
    giant_temperature_bounds,
};
use super::super::super::{
    LuminosityClass, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M, SpectralClass,
    StellarClassification, StellarClassificationError, approximate_stellar_classification,
    effective_temperature_k,
};
use super::super::types::{StellarPhysicalProperties, StellarPopulationError};
use super::classes::{evolved_mass_range, is_hot, subgiant_mass_range};
use super::{ensure_positive_finite, log_surface_gravity_cgs, require_range};

const DWARF_MASS_SCATTER: (f64, f64) = (0.985, 1.015);
const DWARF_RADIUS_SCATTER: (f64, f64) = (0.99, 1.01);
const GIANT_MASS_SOLAR: (f64, f64) = (0.8, 2.5);

pub(super) fn validate(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
) -> Result<(), StellarPopulationError> {
    expected.validate_for_generation()?;
    ensure_positive_finite("mass_kg", properties.mass_kg)?;
    ensure_positive_finite("radius_m", properties.radius_m)?;
    ensure_positive_finite("luminosity_w", properties.luminosity_w)?;
    let temperature_k = effective_temperature_k(properties.luminosity_w, properties.radius_m)
        .ok_or(StellarPopulationError::InvalidPhysicalProperty(
            "temperature_k",
        ))?;

    match expected.luminosity_class {
        LuminosityClass::MainSequence => validate_dwarf(expected, properties, temperature_k)?,
        LuminosityClass::Subgiant => validate_subgiant(expected, properties, temperature_k)?,
        LuminosityClass::Giant => validate_giant(expected, properties, temperature_k)?,
        LuminosityClass::BrightGiant | LuminosityClass::Supergiant => {
            validate_luminous(expected, properties, temperature_k)?
        }
    }

    let actual = approximate_stellar_classification(
        properties.mass_kg,
        properties.radius_m,
        properties.luminosity_w,
    );
    if actual != Some(expected) {
        return Err(StellarPopulationError::ClassificationMismatch { expected, actual });
    }
    Ok(())
}

fn validate_dwarf(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
    temperature_k: f64,
) -> Result<(), StellarPopulationError> {
    let (temperature_min, temperature_max) =
        class_temperature_bounds(expected.spectral_type, LuminosityClass::MainSequence)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let (mass_solar, radius_solar) = dwarf_mass_radius_at_temperature(temperature_k)
        .ok_or(StellarPopulationError::OutsideClassSupport("mass_solar"))?;
    require_range(
        "temperature_k",
        temperature_k,
        (temperature_min, temperature_max),
    )?;
    require_range(
        "mass_kg",
        properties.mass_kg / SOLAR_MASS_KG / mass_solar,
        DWARF_MASS_SCATTER,
    )?;
    require_range(
        "radius_m",
        properties.radius_m / SOLAR_RADIUS_M / radius_solar,
        DWARF_RADIUS_SCATTER,
    )
}

fn validate_subgiant(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
    temperature_k: f64,
) -> Result<(), StellarPopulationError> {
    let (temperature_min, temperature_max) =
        class_temperature_bounds(expected.spectral_type, LuminosityClass::Subgiant)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    let mass_range = subgiant_mass_range(expected.spectral_type.class);
    let log_g_range = if is_hot(expected.spectral_type.class) {
        (3.79, 3.91)
    } else {
        (3.0, 4.0)
    };
    require_range(
        "temperature_k",
        temperature_k,
        (temperature_min, temperature_max),
    )?;
    require_range("mass_kg", properties.mass_kg / SOLAR_MASS_KG, mass_range)?;
    require_range(
        "log_g_cgs",
        log_surface_gravity_cgs(properties.mass_kg, properties.radius_m),
        log_g_range,
    )
}

fn validate_giant(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
    temperature_k: f64,
) -> Result<(), StellarPopulationError> {
    if is_hot(expected.spectral_type.class) {
        let (temperature_min, temperature_max) =
            class_temperature_bounds(expected.spectral_type, LuminosityClass::Giant)
                .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
        require_range(
            "temperature_k",
            temperature_k,
            (temperature_min, temperature_max),
        )?;
        require_range(
            "mass_kg",
            properties.mass_kg / SOLAR_MASS_KG,
            evolved_mass_range(expected.spectral_type.class, LuminosityClass::Giant),
        )?;
        return require_range(
            "log_g_cgs",
            log_surface_gravity_cgs(properties.mass_kg, properties.radius_m),
            (3.70, 3.80),
        );
    }
    if matches!(
        expected.spectral_type.class,
        SpectralClass::K | SpectralClass::M
    ) {
        let (temperature_min, temperature_max) =
            giant_temperature_bounds(expected.spectral_type)
                .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
        let (radius_min, radius_max) = giant_radius_support(expected.spectral_type)
            .ok_or(StellarPopulationError::OutsideClassSupport("radius_m"))?;
        require_range(
            "temperature_k",
            temperature_k,
            (temperature_min, temperature_max),
        )?;
        require_range(
            "mass_kg",
            properties.mass_kg / SOLAR_MASS_KG,
            GIANT_MASS_SOLAR,
        )?;
        return require_range(
            "radius_m",
            properties.radius_m / SOLAR_RADIUS_M,
            (radius_min, radius_max),
        );
    }

    let (temperature_min, temperature_max) =
        class_temperature_bounds(expected.spectral_type, LuminosityClass::Giant)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    require_range(
        "temperature_k",
        temperature_k,
        (temperature_min, temperature_max),
    )?;
    require_range(
        "mass_kg",
        properties.mass_kg / SOLAR_MASS_KG,
        evolved_mass_range(expected.spectral_type.class, LuminosityClass::Giant),
    )?;
    require_range(
        "log_g_cgs",
        log_surface_gravity_cgs(properties.mass_kg, properties.radius_m),
        (f64::MIN, 3.0),
    )?;
    require_range(
        "luminosity_solar",
        properties.luminosity_w / SOLAR_LUMINOSITY_W,
        (0.0, 2_000.0),
    )
}

fn validate_luminous(
    expected: StellarClassification,
    properties: StellarPhysicalProperties,
    temperature_k: f64,
) -> Result<(), StellarPopulationError> {
    let luminosity_class = expected.luminosity_class;
    let (temperature_min, temperature_max) =
        class_temperature_bounds(expected.spectral_type, luminosity_class)
            .ok_or(StellarPopulationError::OutsideClassSupport("temperature_k"))?;
    require_range(
        "temperature_k",
        temperature_k,
        (temperature_min, temperature_max),
    )?;
    require_range(
        "mass_kg",
        properties.mass_kg / SOLAR_MASS_KG,
        evolved_mass_range(expected.spectral_type.class, luminosity_class),
    )?;

    if is_hot(expected.spectral_type.class) {
        let log_g_range = match luminosity_class {
            LuminosityClass::BrightGiant => (3.55, 3.70),
            LuminosityClass::Supergiant => (f64::MIN, 3.55),
            LuminosityClass::MainSequence | LuminosityClass::Subgiant | LuminosityClass::Giant => {
                return Err(
                    StellarClassificationError::UnsupportedGenerationCombination {
                        spectral_class: expected.spectral_type.class,
                        luminosity_class,
                    }
                    .into(),
                );
            }
        };
        return require_range(
            "log_g_cgs",
            log_surface_gravity_cgs(properties.mass_kg, properties.radius_m),
            log_g_range,
        );
    }

    require_range(
        "log_g_cgs",
        log_surface_gravity_cgs(properties.mass_kg, properties.radius_m),
        (f64::MIN, 3.0),
    )?;
    let luminosity_solar = properties.luminosity_w / SOLAR_LUMINOSITY_W;
    let luminosity_range = match luminosity_class {
        LuminosityClass::BrightGiant => (2_000.0, 10_000.0),
        LuminosityClass::Supergiant => (10_000.0, f64::MAX),
        LuminosityClass::MainSequence | LuminosityClass::Subgiant | LuminosityClass::Giant => {
            return Err(
                StellarClassificationError::UnsupportedGenerationCombination {
                    spectral_class: expected.spectral_type.class,
                    luminosity_class,
                }
                .into(),
            );
        }
    };
    require_range("luminosity_solar", luminosity_solar, luminosity_range)
}
