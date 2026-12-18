use std::fmt;

use super::model::{
    BodyPath, GENERATION_VERSION, GeneratedSystem, GenerationConfig, GenerationConfigError,
    SystemId,
};

mod minor_moon_fixtures;
mod minor_moons;
mod moons;
mod orbit_layout;
mod orbit_limits;
mod physical;
mod planets;
mod random;
mod ring_validation;
mod rings;
mod spin;
mod stars;
mod validation;

#[derive(Clone, Debug, PartialEq)]
pub enum GenerationError {
    InvalidConfig(GenerationConfigError),
    InsufficientStableMoonCapacity { requested: u8, available: u8 },
    InvalidDerivedValue(&'static str),
    MissingForcedRingHost,
    ForcedRingUnavailable { host: super::model::BodyId },
    MissingForcedRingSpecimenHost,
    ForcedRingCrossingUnavailable { host: super::model::BodyId },
    ForcedRingEmbeddedUnavailable { host: super::model::BodyId },
    ForcedRingFastEncounterUnavailable { host: super::model::BodyId },
    ForcedRingRetrogradeUnavailable { host: super::model::BodyId },
}

impl fmt::Display for GenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(error) => error.fmt(formatter),
            Self::InsufficientStableMoonCapacity {
                requested,
                available,
            } => write!(
                formatter,
                "requested at least {requested} moons but only {available} stable moon orbits fit"
            ),
            Self::InvalidDerivedValue(name) => {
                write!(formatter, "generated {name} is not finite and positive")
            }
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
            Self::MissingForcedRingSpecimenHost => write!(
                formatter,
                "forced ring-interaction minor-moon fixture requires a gas giant with generated rings"
            ),
            Self::ForcedRingCrossingUnavailable { host } => write!(
                formatter,
                "forced ring-crossing minor moon has no valid orbit around {host}"
            ),
            Self::ForcedRingEmbeddedUnavailable { host } => write!(
                formatter,
                "forced ring-embedded minor moon has no valid orbit around {host}"
            ),
            Self::ForcedRingFastEncounterUnavailable { host } => write!(
                formatter,
                "forced ring fast-encounter minor moon has no valid orbit around {host}"
            ),
            Self::ForcedRingRetrogradeUnavailable { host } => write!(
                formatter,
                "forced ring-retrograde minor moon has no valid orbit around {host}"
            ),
        }
    }
}

impl std::error::Error for GenerationError {}

impl From<GenerationConfigError> for GenerationError {
    fn from(error: GenerationConfigError) -> Self {
        Self::InvalidConfig(error)
    }
}

/// Generate a canonical analytic star system without creating a window or GPU device.
pub fn generate_system(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
) -> Result<GeneratedSystem, GenerationError> {
    let settings = config.resolve()?;
    let mut star_count_rng =
        random::rng_for(seed, BodyPath::Star, random::GenerationStage::StarCount);
    let star_count = random::sample_profiled_count(
        &mut star_count_rng,
        settings.star_count,
        settings.star_count_probabilities,
    );
    let (frames, mut stars, planet_parent_frame) =
        stars::generate_stars(seed, id, star_count, &settings)?;
    let star_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
    physical::ensure_positive_finite("total stellar mass", star_mass_kg)?;
    let star_id = stars[0].id;

    let mut planets = planets::generate_planets(
        seed,
        id,
        star_count,
        star_id,
        planet_parent_frame,
        &settings,
    )?;
    rings::generate_ring_systems(seed, &mut planets, star_mass_kg, &settings)?;
    let moon_plan = moons::plan_moons(seed, &planets, star_mass_kg, &settings)?;

    let mut bodies =
        Vec::with_capacity(stars.len() + planets.len() + usize::from(moon_plan.total_count));
    bodies.append(&mut stars);
    moons::append_planets_and_moons(seed, id, planets, moon_plan, &settings, &mut bodies)?;
    minor_moons::append_minor_moons(seed, id, star_mass_kg, &settings, &mut bodies)?;

    validation::validate_generated_bodies(&bodies, &frames)?;

    Ok(GeneratedSystem {
        id,
        seed,
        generator_version: GENERATION_VERSION,
        config: GenerationConfig {
            profile_weights: settings.profile_weights,
            overrides: config.overrides,
            gas_giant_appearance: settings.gas_giant_appearance,
            minor_moons: settings.minor_moons,
        },
        resolved_config: settings,
        frames,
        bodies,
    })
}
