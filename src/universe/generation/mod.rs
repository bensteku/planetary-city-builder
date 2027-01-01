use std::fmt;

use super::model::{GenerationConfigError, StellarPopulationError};
use super::naming::NameConditionError;

mod habitability_screen;
mod minor_moon_orbits;
mod minor_moon_population;
mod minor_moon_properties;
mod minor_moons;
mod moons;
mod orbit_layout;
mod orbit_limits;
mod orbital_host;
mod physical;
mod pipeline;
mod planet_zones;
mod planets;
mod progress;
mod random;
mod ring_validation;
mod rings;
mod spin;
mod star_like_objects;
mod stars;
mod stellar_orbits;
mod validation;

pub use habitability_screen::HabitabilityScreenGenerationError;
pub(crate) use pipeline::{assess_habitability_planets, rebuild_habitability_screen};
pub use pipeline::{
    generate_system, generate_system_with_name_catalog,
    generate_system_with_name_catalog_and_progress, generate_system_with_progress,
};
pub use progress::{GenerationProgress, GenerationStage, GenerationStageStatus};

#[derive(Clone, Debug, PartialEq)]
pub enum GenerationError {
    InvalidConfig(GenerationConfigError),
    InvalidDerivedValue(&'static str),
    HabitabilityScreen(habitability_screen::HabitabilityScreenGenerationError),
    NameCondition(NameConditionError),
    StellarPopulation(StellarPopulationError),
    NoStablePlanetOrbitZone,
    MissingForcedRingHost,
    ForcedRingUnavailable { host: super::model::BodyId },
}

impl fmt::Display for GenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(error) => error.fmt(formatter),
            Self::InvalidDerivedValue(name) => {
                write!(formatter, "generated {name} is not finite and positive")
            }
            Self::HabitabilityScreen(error) => {
                write!(formatter, "habitability screen generation failed: {error}")
            }
            Self::NameCondition(error) => write!(formatter, "name generation failed: {error}"),
            Self::StellarPopulation(error) => {
                write!(formatter, "stellar population generation failed: {error}")
            }
            Self::NoStablePlanetOrbitZone => write!(
                formatter,
                "the configured planetary orbit ranges do not intersect a stable multi-star zone"
            ),
            Self::MissingForcedRingHost => {
                write!(
                    formatter,
                    "forced ring selector requires at least one gas giant"
                )
            }
            Self::ForcedRingUnavailable { host } => {
                write!(
                    formatter,
                    "forced gas giant {host} has no stable ring region"
                )
            }
        }
    }
}

impl std::error::Error for GenerationError {}

impl From<GenerationConfigError> for GenerationError {
    fn from(error: GenerationConfigError) -> Self {
        Self::InvalidConfig(error)
    }
}

impl From<habitability_screen::HabitabilityScreenGenerationError> for GenerationError {
    fn from(error: habitability_screen::HabitabilityScreenGenerationError) -> Self {
        Self::HabitabilityScreen(error)
    }
}

impl From<StellarPopulationError> for GenerationError {
    fn from(error: StellarPopulationError) -> Self {
        Self::StellarPopulation(error)
    }
}

impl From<NameConditionError> for GenerationError {
    fn from(error: NameConditionError) -> Self {
        Self::NameCondition(error)
    }
}
