use super::super::constants::MAX_GENERATED_STAR_MASS_KG;
use super::super::stellar_population::StellarPhysicalConstraints;
use super::super::{
    LuminosityClass, SpectralClass, SpectralSubtype, SpectralType, StellarClassification,
    StellarPopulationError, class_supports_constraints, dwarf_reference_mass_solar,
};
use super::config::{GenerationConfigError, GenerationOverrides};
use super::stellar_population_weights::{StellarPopulationSettings, StellarPopulationWeights};
use super::validation::{validate_range_bounds, validate_value_range};

const POPULATION_CLASSES: [(SpectralClass, LuminosityClass); 35] = [
    (SpectralClass::A, LuminosityClass::MainSequence),
    (SpectralClass::F, LuminosityClass::MainSequence),
    (SpectralClass::G, LuminosityClass::MainSequence),
    (SpectralClass::K, LuminosityClass::MainSequence),
    (SpectralClass::M, LuminosityClass::MainSequence),
    (SpectralClass::A, LuminosityClass::Subgiant),
    (SpectralClass::F, LuminosityClass::Subgiant),
    (SpectralClass::G, LuminosityClass::Subgiant),
    (SpectralClass::K, LuminosityClass::Subgiant),
    (SpectralClass::M, LuminosityClass::Subgiant),
    (SpectralClass::K, LuminosityClass::Giant),
    (SpectralClass::M, LuminosityClass::Giant),
    (SpectralClass::O, LuminosityClass::MainSequence),
    (SpectralClass::B, LuminosityClass::MainSequence),
    (SpectralClass::O, LuminosityClass::Subgiant),
    (SpectralClass::B, LuminosityClass::Subgiant),
    (SpectralClass::A, LuminosityClass::Giant),
    (SpectralClass::F, LuminosityClass::Giant),
    (SpectralClass::G, LuminosityClass::Giant),
    (SpectralClass::O, LuminosityClass::Supergiant),
    (SpectralClass::B, LuminosityClass::Supergiant),
    (SpectralClass::A, LuminosityClass::Supergiant),
    (SpectralClass::F, LuminosityClass::Supergiant),
    (SpectralClass::G, LuminosityClass::Supergiant),
    (SpectralClass::K, LuminosityClass::Supergiant),
    (SpectralClass::M, LuminosityClass::Supergiant),
    (SpectralClass::O, LuminosityClass::BrightGiant),
    (SpectralClass::B, LuminosityClass::BrightGiant),
    (SpectralClass::A, LuminosityClass::BrightGiant),
    (SpectralClass::F, LuminosityClass::BrightGiant),
    (SpectralClass::G, LuminosityClass::BrightGiant),
    (SpectralClass::K, LuminosityClass::BrightGiant),
    (SpectralClass::M, LuminosityClass::BrightGiant),
    (SpectralClass::O, LuminosityClass::Giant),
    (SpectralClass::B, LuminosityClass::Giant),
];

pub(super) fn normalize_stellar_population(
    settings: StellarPopulationSettings,
) -> Result<StellarPopulationSettings, GenerationConfigError> {
    let weights = settings.weights.as_array();
    let total = weights.iter().sum::<f64>();
    if weights
        .iter()
        .any(|weight| !weight.is_finite() || *weight < 0.0)
        || !total.is_finite()
        || total <= 0.0
    {
        return Err(GenerationConfigError::InvalidStellarPopulationWeights);
    }
    let normalized = weights.map(|weight| weight / total);
    Ok(StellarPopulationSettings {
        weights: StellarPopulationWeights::from_array(normalized),
    })
}

pub(super) fn resolve_stellar_population(
    settings: StellarPopulationSettings,
    overrides: &GenerationOverrides,
) -> Result<StellarPopulationSettings, GenerationConfigError> {
    let settings = normalize_stellar_population(settings)?;
    let constraints = StellarPhysicalConstraints {
        mass_kg: overrides.star_mass_kg.map(|range| (range.min, range.max)),
        radius_multiplier: overrides
            .star_radius_multiplier
            .map(|range| (range.min, range.max)),
        luminosity_multiplier: overrides
            .star_luminosity_multiplier
            .map(|range| (range.min, range.max)),
    };
    if let Some(range) = overrides.star_mass_kg {
        validate_value_range("star mass", range)?;
        validate_range_bounds(
            "star mass",
            range,
            f64::MIN_POSITIVE,
            MAX_GENERATED_STAR_MASS_KG,
        )?;
    }
    if let Some(range) = overrides.star_radius_multiplier {
        validate_value_range("star radius multiplier", range)?;
    }
    if let Some(range) = overrides.star_luminosity_multiplier {
        validate_value_range("star luminosity multiplier", range)?;
    }
    validate_weighted_stellar_support(settings.weights, constraints)?;
    Ok(settings)
}

pub(super) fn validate_weighted_stellar_support(
    weights: StellarPopulationWeights,
    constraints: StellarPhysicalConstraints,
) -> Result<(), GenerationConfigError> {
    for (index, weight) in weights.as_array().into_iter().enumerate() {
        if weight <= 0.0 {
            continue;
        }
        let (spectral_class, luminosity_class) = POPULATION_CLASSES[index];
        if !has_compatible_subtype(spectral_class, luminosity_class, constraints) {
            return Err(GenerationConfigError::IncompatibleStellarOverrides);
        }
    }
    Ok(())
}

pub(crate) fn select_stellar_class(
    weights: StellarPopulationWeights,
    constraints: StellarPhysicalConstraints,
    population_quantile: f64,
    subtype_quantile: f64,
) -> Result<StellarClassification, StellarPopulationError> {
    let normalized_weights = weights.as_array();
    let mut remaining = population_quantile;
    let mut selected = None;
    for (index, weight) in normalized_weights.into_iter().enumerate() {
        if remaining < weight {
            selected = Some(index);
            break;
        }
        remaining -= weight;
    }
    let index = selected.unwrap_or_else(|| {
        normalized_weights
            .iter()
            .rposition(|weight| *weight > 0.0)
            .unwrap_or(0)
    });
    let (spectral_class, luminosity_class) = POPULATION_CLASSES[index];
    sample_subtype(
        spectral_class,
        luminosity_class,
        constraints,
        subtype_quantile,
    )
}

fn has_compatible_subtype(
    spectral_class: SpectralClass,
    luminosity_class: LuminosityClass,
    constraints: StellarPhysicalConstraints,
) -> bool {
    subtype_count(spectral_class, luminosity_class).is_some_and(|(first, last)| {
        (first..=last).any(|subtype| {
            classification(spectral_class, luminosity_class, subtype)
                .is_some_and(|target| class_supports_constraints(target, constraints))
        })
    })
}

fn sample_subtype(
    spectral_class: SpectralClass,
    luminosity_class: LuminosityClass,
    constraints: StellarPhysicalConstraints,
    subtype_quantile: f64,
) -> Result<StellarClassification, StellarPopulationError> {
    let (first, last) = subtype_count(spectral_class, luminosity_class).ok_or(
        StellarPopulationError::OutsideClassSupport("spectral subtype"),
    )?;
    let mut total_weight = 0.0;
    for subtype in first..=last {
        let Some(target) = classification(spectral_class, luminosity_class, subtype) else {
            continue;
        };
        if class_supports_constraints(target, constraints) {
            total_weight += subtype_weight(target);
        }
    }
    if total_weight <= 0.0 {
        return Err(StellarPopulationError::OutsideClassSupport(
            "stellar class override intersection",
        ));
    }

    let mut remaining = subtype_quantile * total_weight;
    for subtype in first..=last {
        let Some(target) = classification(spectral_class, luminosity_class, subtype) else {
            continue;
        };
        if !class_supports_constraints(target, constraints) {
            continue;
        }
        let weight = subtype_weight(target);
        if remaining < weight {
            return Ok(target);
        }
        remaining -= weight;
    }
    (first..=last)
        .filter_map(|subtype| classification(spectral_class, luminosity_class, subtype))
        .find(|target| class_supports_constraints(*target, constraints))
        .ok_or(StellarPopulationError::OutsideClassSupport(
            "stellar class override intersection",
        ))
}

fn subtype_count(
    spectral_class: SpectralClass,
    luminosity_class: LuminosityClass,
) -> Option<(u8, u8)> {
    match (spectral_class, luminosity_class) {
        (SpectralClass::O | SpectralClass::B, LuminosityClass::MainSequence) => Some((0, 9)),
        (
            SpectralClass::A
            | SpectralClass::F
            | SpectralClass::G
            | SpectralClass::K
            | SpectralClass::M,
            LuminosityClass::MainSequence | LuminosityClass::Subgiant,
        ) => Some((0, 9)),
        (SpectralClass::O | SpectralClass::B, LuminosityClass::Subgiant) => Some((0, 9)),
        (SpectralClass::O | SpectralClass::B, LuminosityClass::Giant) => Some((0, 9)),
        (SpectralClass::K, LuminosityClass::Giant) => Some((1, 9)),
        (SpectralClass::M, LuminosityClass::Giant) => Some((0, 4)),
        (SpectralClass::A | SpectralClass::F | SpectralClass::G, LuminosityClass::Giant) => {
            Some((0, 9))
        }
        (
            SpectralClass::O
            | SpectralClass::B
            | SpectralClass::A
            | SpectralClass::F
            | SpectralClass::G
            | SpectralClass::K
            | SpectralClass::M,
            LuminosityClass::Supergiant | LuminosityClass::BrightGiant,
        ) => Some((0, 9)),
    }
}

fn classification(
    spectral_class: SpectralClass,
    luminosity_class: LuminosityClass,
    subtype: u8,
) -> Option<StellarClassification> {
    let subtype = SpectralSubtype::new(subtype).ok()?;
    Some(StellarClassification::new(
        SpectralType::new(spectral_class, subtype),
        luminosity_class,
    ))
}

fn subtype_weight(classification: StellarClassification) -> f64 {
    if classification.luminosity_class != LuminosityClass::MainSequence {
        return 1.0;
    }
    let Some(mass_solar) = dwarf_reference_mass_solar(classification.spectral_type) else {
        return 0.0;
    };
    if mass_solar < 0.5 {
        mass_solar.powf(-1.3)
    } else {
        0.5_f64.powf(-1.3) * (mass_solar / 0.5).powf(-2.3)
    }
}
