use std::{error::Error, fmt};

use super::super::{StellarClassification, StellarClassificationError};

/// A coherent stellar tuple. Mass is in kg, radius in m and luminosity in W.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StellarPhysicalProperties {
    pub mass_kg: f64,
    pub radius_m: f64,
    pub luminosity_w: f64,
}

/// Independent unit-interval coordinates for a deterministic class-conditioned sample.
///
/// The first coordinate selects temperature within a subtype. For class V, the remaining
/// coordinates select small mass/radius scatter around the reference sequence. For class IV,
/// they select mass and log surface gravity. For class III, they select mass and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StellarSampleQuantiles {
    pub subtype_position: f64,
    pub mass_position: f64,
    pub size_or_gravity_position: f64,
}

/// Hard constraints on class-relative physical sampling.
///
/// Mass bounds are in kg. Radius and luminosity multiplier bounds are dimensionless factors
/// relative to the selected class reference tuple; the luminosity factor must agree with the
/// radius factor because luminosity is derived from effective temperature and radius.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StellarPhysicalConstraints {
    pub mass_kg: Option<(f64, f64)>,
    pub radius_multiplier: Option<(f64, f64)>,
    pub luminosity_multiplier: Option<(f64, f64)>,
}

impl StellarSampleQuantiles {
    pub const fn new(
        subtype_position: f64,
        mass_position: f64,
        size_or_gravity_position: f64,
    ) -> Self {
        Self {
            subtype_position,
            mass_position,
            size_or_gravity_position,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StellarPopulationError {
    UnsupportedClassification(StellarClassificationError),
    InvalidQuantile(&'static str),
    InvalidPhysicalProperty(&'static str),
    OutsideClassSupport(&'static str),
    ClassificationMismatch {
        expected: StellarClassification,
        actual: Option<StellarClassification>,
    },
}

impl fmt::Display for StellarPopulationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedClassification(error) => write!(formatter, "{error}"),
            Self::InvalidQuantile(name) => write!(
                formatter,
                "stellar sample quantile {name} must be finite and in [0, 1]"
            ),
            Self::InvalidPhysicalProperty(name) => write!(
                formatter,
                "stellar physical property {name} must be finite and positive"
            ),
            Self::OutsideClassSupport(name) => write!(
                formatter,
                "stellar physical property {name} is outside the selected class support"
            ),
            Self::ClassificationMismatch { expected, actual } => match actual {
                Some(actual) => write!(
                    formatter,
                    "stellar tuple classified as {actual}, but the selected population is {expected}"
                ),
                None => write!(
                    formatter,
                    "stellar tuple has no supported ordinary-star label, but the selected population is {expected}"
                ),
            },
        }
    }
}

impl Error for StellarPopulationError {}

impl From<StellarClassificationError> for StellarPopulationError {
    fn from(error: StellarClassificationError) -> Self {
        Self::UnsupportedClassification(error)
    }
}
