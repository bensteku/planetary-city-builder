use std::fmt;

use super::model::{
    BodyPath, GENERATION_VERSION, GeneratedSystem, GenerationConfig, GenerationConfigError,
    SystemId,
};

mod minor_moon_orbits;
mod minor_moon_population;
mod minor_moon_properties;
mod minor_moons;
mod moons;
mod orbit_layout;
mod orbit_limits;
mod orbital_host;
mod physical;
mod planet_zones;
mod planets;
mod random;
mod ring_validation;
mod rings;
mod spin;
mod stars;
mod stellar_orbits;
mod validation;

#[derive(Clone, Debug, PartialEq)]
pub enum GenerationError {
    InvalidConfig(GenerationConfigError),
    InvalidDerivedValue(&'static str),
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
    let (frames, stars, planet_parent_frame) =
        stars::generate_stars(seed, id, star_count, &settings)?;
    let star_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
    physical::ensure_positive_finite("total stellar mass", star_mass_kg)?;
    let mut planets = planets::generate_planets(
        seed,
        id,
        star_count,
        &stars,
        &frames,
        planet_parent_frame,
        &settings,
    )?;
    rings::generate_ring_systems(seed, &mut planets, &stars, &frames, &settings)?;
    let moon_plan = moons::plan_moons(seed, &planets, &stars, &frames, &settings)?;

    let mut bodies =
        Vec::with_capacity(stars.len() + planets.len() + usize::from(moon_plan.total_count));
    bodies.extend(stars.iter().cloned());
    moons::append_planets_and_moons(seed, id, planets, moon_plan, &settings, &mut bodies)?;
    minor_moons::append_minor_moons(seed, id, &stars, &frames, &settings, &mut bodies)?;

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
