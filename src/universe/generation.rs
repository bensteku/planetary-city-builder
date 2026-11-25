use std::fmt;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, GENERATION_VERSION, GeneratedSystem,
    GenerationConfig, GenerationConfigError, MAX_MOONS_PER_PLANET, MOON_SPACING_RATIO,
    OrbitElements, SOLAR_MASS_KG, SOLAR_RADIUS_M, SystemId, ValueRange,
};

const PLANET_ORBIT_JITTER_FRACTION: f64 = 0.1;
const MOON_ROCHE_FACTOR: f64 = 2.5;
const MOON_CLEARANCE_FACTOR: f64 = 3.0;
const MOON_STABLE_HILL_FRACTION: f64 = 0.3;

#[derive(Clone, Copy)]
#[repr(u8)]
enum GenerationStage {
    PlanetCount = 1,
    MoonCount = 2,
    MoonHostOrder = 3,
    StarPhysical = 4,
    PlanetKind = 5,
    PlanetPhysical = 6,
    PlanetOrbitAxis = 7,
    PlanetOrbitPhase = 8,
    MoonKind = 9,
    MoonPhysical = 10,
    MoonOrbitAxis = 11,
    MoonOrbitPhase = 12,
    PlanetOrbitShape = 13,
    PlanetOrbitOrientation = 14,
    MoonOrbitShape = 15,
    MoonOrbitOrientation = 16,
    PlanetOrbitPlane = 17,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GenerationError {
    InvalidConfig(GenerationConfigError),
    InsufficientStableMoonCapacity { requested: u8, available: u8 },
    InvalidDerivedValue(&'static str),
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
        }
    }
}

impl std::error::Error for GenerationError {}

impl From<GenerationConfigError> for GenerationError {
    fn from(error: GenerationConfigError) -> Self {
        Self::InvalidConfig(error)
    }
}

#[derive(Clone, Copy)]
struct MoonOrbitBounds {
    inner_m: f64,
    outer_m: f64,
}

/// Generate a canonical single-star system without creating a window or GPU device.
pub fn generate_system(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
) -> Result<GeneratedSystem, GenerationError> {
    config.validate()?;

    let star_id = BodyId::star(id);
    let mut star_rng = rng_for(seed, BodyPath::Star, GenerationStage::StarPhysical);
    let star_mass_kg = sample_range(&mut star_rng, config.star_mass_kg);
    let star_radius_m = SOLAR_RADIUS_M * (star_mass_kg / SOLAR_MASS_KG).powf(0.8);
    ensure_positive_finite("star radius", star_radius_m)?;
    let star = BodyRecord {
        id: star_id,
        parent: None,
        kind: BodyKind::Star,
        mass_kg: star_mass_kg,
        radius_m: star_radius_m,
        orbit: None,
    };

    let mut count_rng = rng_for(seed, BodyPath::Star, GenerationStage::PlanetCount);
    let planet_count = sample_count(&mut count_rng, config.planet_count);
    let planet_orbits = generate_planet_orbits(seed, planet_count, config.planet_orbit_radius_m);

    let mut planets = Vec::with_capacity(usize::from(planet_count));
    for (index, orbit_radius_m) in planet_orbits.into_iter().enumerate() {
        let index = index as u8;
        let path = BodyPath::Planet { index };
        let mut kind_rng = rng_for(seed, path, GenerationStage::PlanetKind);
        let kind = if kind_rng.random_bool(config.gas_giant_probability) {
            BodyKind::GasGiant
        } else {
            BodyKind::RockyPlanet
        };

        let (radius_range, density_range) = match kind {
            BodyKind::RockyPlanet => (
                config.rocky_planet_radius_m,
                config.rocky_planet_density_kg_m3,
            ),
            BodyKind::GasGiant => (config.gas_giant_radius_m, config.gas_giant_density_kg_m3),
            BodyKind::Star | BodyKind::RockyMoon | BodyKind::IcyMoon => {
                return Err(GenerationError::InvalidDerivedValue("planet kind"));
            }
        };
        let mut physical_rng = rng_for(seed, path, GenerationStage::PlanetPhysical);
        let radius_m = sample_range(&mut physical_rng, radius_range);
        let density_kg_m3 = sample_range(&mut physical_rng, density_range);
        let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
        ensure_positive_finite("planet mass", mass_kg)?;

        let mut shape_rng = rng_for(seed, path, GenerationStage::PlanetOrbitShape);
        let eccentricity = sample_range(&mut shape_rng, config.planet_eccentricity);
        let mut orientation_rng = rng_for(seed, path, GenerationStage::PlanetOrbitOrientation);
        let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
        let mut plane_rng = rng_for(seed, path, GenerationStage::PlanetOrbitPlane);
        let inclination_rad = sample_range(&mut plane_rng, config.planet_inclination_rad);
        let longitude_ascending_node_rad = plane_rng.random_range(0.0..std::f64::consts::TAU);
        let mut orbit_rng = rng_for(seed, path, GenerationStage::PlanetOrbitPhase);
        planets.push(BodyRecord {
            id: BodyId::planet(id, index),
            parent: Some(star_id),
            kind,
            mass_kg,
            radius_m,
            orbit: Some(orbit_elements(
                orbit_radius_m,
                eccentricity,
                inclination_rad,
                longitude_ascending_node_rad,
                argument_of_periapsis_rad,
                orbit_rng.random_range(0.0..std::f64::consts::TAU),
            )),
        });
    }

    let moon_bounds: Vec<Option<MoonOrbitBounds>> = planets
        .iter()
        .map(|planet| stable_moon_orbit_bounds(planet, star_mass_kg, config))
        .collect();
    let moon_capacities: Vec<u8> = moon_bounds
        .iter()
        .map(|bounds| {
            bounds.map_or(0, |bounds| {
                moon_capacity(bounds, config.moon_eccentricity.max)
            })
        })
        .collect();
    let available_moons: u8 = moon_capacities
        .iter()
        .copied()
        .sum::<u8>()
        .min(config.moon_count.max);
    if available_moons < config.moon_count.min {
        return Err(GenerationError::InsufficientStableMoonCapacity {
            requested: config.moon_count.min,
            available: available_moons,
        });
    }

    let mut moon_count_rng = rng_for(seed, BodyPath::Star, GenerationStage::MoonCount);
    let moon_count = sample_count(
        &mut moon_count_rng,
        CountRange::new(config.moon_count.min, available_moons),
    );
    let moon_counts = allocate_moons(seed, moon_count, &moon_capacities);

    let mut bodies = Vec::with_capacity(1 + planets.len() + usize::from(moon_count));
    bodies.push(star);
    for (planet_index, planet) in planets.into_iter().enumerate() {
        let bounds = moon_bounds[planet_index];
        let planet_id = planet.id;
        let planet_orbit = planet.orbit.expect("generated planet has orbital elements");
        bodies.push(planet);
        let count = moon_counts[planet_index];
        if count == 0 {
            continue;
        }
        let bounds = bounds.expect("a planet allocated moons has a stable orbit annulus");
        for moon_index in 0..count {
            let path = BodyPath::Moon {
                planet_index: planet_index as u8,
                moon_index,
            };
            let mut kind_rng = rng_for(seed, path, GenerationStage::MoonKind);
            let kind = if kind_rng.random_bool(config.icy_moon_probability) {
                BodyKind::IcyMoon
            } else {
                BodyKind::RockyMoon
            };

            let mut physical_rng = rng_for(seed, path, GenerationStage::MoonPhysical);
            let radius_m = sample_range(&mut physical_rng, config.moon_radius_m);
            let density_kg_m3 = sample_range(&mut physical_rng, config.moon_density_kg_m3);
            let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
            ensure_positive_finite("moon mass", mass_kg)?;
            let mut shape_rng = rng_for(seed, path, GenerationStage::MoonOrbitShape);
            let eccentricity = sample_range(&mut shape_rng, config.moon_eccentricity);
            let mut orientation_rng = rng_for(seed, path, GenerationStage::MoonOrbitOrientation);
            let argument_of_periapsis_rad =
                orientation_rng.random_range(0.0..std::f64::consts::TAU);
            let mut axis_rng = rng_for(seed, path, GenerationStage::MoonOrbitAxis);
            let moon_axis_m = moon_orbit_axis(bounds, count, moon_index, &mut axis_rng);
            let mut orbit_rng = rng_for(seed, path, GenerationStage::MoonOrbitPhase);

            bodies.push(BodyRecord {
                id: BodyId::moon(id, planet_index as u8, moon_index),
                parent: Some(planet_id),
                kind,
                mass_kg,
                radius_m,
                orbit: Some(orbit_elements(
                    moon_axis_m,
                    eccentricity,
                    planet_orbit.inclination_rad,
                    planet_orbit.longitude_ascending_node_rad,
                    argument_of_periapsis_rad,
                    orbit_rng.random_range(0.0..std::f64::consts::TAU),
                )),
            });
        }
    }

    validate_generated_bodies(&bodies)?;

    Ok(GeneratedSystem {
        id,
        seed,
        generator_version: GENERATION_VERSION,
        config: config.clone(),
        bodies,
    })
}

fn validate_generated_bodies(bodies: &[BodyRecord]) -> Result<(), GenerationError> {
    for body in bodies {
        ensure_positive_finite("body mass", body.mass_kg)?;
        ensure_positive_finite("body radius", body.radius_m)?;
        ensure_positive_finite("surface gravity", body.surface_gravity_m_s2())?;
        if let Some(orbit) = body.orbit {
            ensure_positive_finite("semi-major axis", orbit.semi_major_axis_m)?;
            let parent_mass_kg = body
                .parent
                .and_then(|parent_id| bodies.iter().find(|parent| parent.id == parent_id))
                .map(|parent| parent.mass_kg)
                .ok_or(GenerationError::InvalidDerivedValue("orbit parent mass"))?;
            ensure_positive_finite(
                "orbital period",
                orbit.period_s(parent_mass_kg, body.mass_kg),
            )?;
        }
    }
    Ok(())
}

fn generate_planet_orbits(seed: u64, count: u8, range: ValueRange) -> Vec<f64> {
    if count == 0 {
        return Vec::new();
    }

    let log_min = range.min.ln();
    let log_span = range.max.ln() - range.min.ln();
    if count == 1 {
        let mut rng = rng_for(
            seed,
            BodyPath::Planet { index: 0 },
            GenerationStage::PlanetOrbitAxis,
        );
        return vec![sample_log_range(&mut rng, range)];
    }

    let log_step = log_span / (f64::from(count) + 1.0);
    (0..count)
        .map(|index| {
            let mut rng = rng_for(
                seed,
                BodyPath::Planet { index },
                GenerationStage::PlanetOrbitAxis,
            );
            let jitter =
                rng.random_range(-PLANET_ORBIT_JITTER_FRACTION..=PLANET_ORBIT_JITTER_FRACTION);
            (log_min + (f64::from(index) + 1.0 + jitter) * log_step).exp()
        })
        .collect()
}

fn stable_moon_orbit_bounds(
    planet: &BodyRecord,
    star_mass_kg: f64,
    config: &GenerationConfig,
) -> Option<MoonOrbitBounds> {
    let planet_orbit = planet.orbit?;
    let planet_periapsis_m = planet_orbit.semi_major_axis_m * (1.0 - planet_orbit.eccentricity);
    let hill_radius_m = planet_periapsis_m * (planet.mass_kg / (3.0 * star_mass_kg)).cbrt();
    let physical_inner_m =
        (MOON_ROCHE_FACTOR * planet.radius_m).max(MOON_CLEARANCE_FACTOR * config.moon_radius_m.max);
    let physical_outer_m = MOON_STABLE_HILL_FRACTION * hill_radius_m;
    let inner_m = physical_inner_m / (1.0 - config.moon_eccentricity.max);
    let outer_m = physical_outer_m / (1.0 + config.moon_eccentricity.max);
    (inner_m.is_finite() && outer_m.is_finite() && outer_m > inner_m)
        .then_some(MoonOrbitBounds { inner_m, outer_m })
}

fn moon_capacity(bounds: MoonOrbitBounds, max_eccentricity: f64) -> u8 {
    let log_span = bounds.outer_m.ln() - bounds.inner_m.ln();
    let minimum_axis_ratio =
        MOON_SPACING_RATIO * (1.0 + max_eccentricity) / (1.0 - max_eccentricity);
    (1..=MAX_MOONS_PER_PLANET)
        .take_while(|count| {
            let log_step = log_span / (f64::from(*count) + 1.0);
            0.8 * log_step >= minimum_axis_ratio.ln()
        })
        .last()
        .unwrap_or(0)
}

fn allocate_moons(seed: u64, count: u8, capacities: &[u8]) -> Vec<u8> {
    let mut allocation = vec![0; capacities.len()];
    let eligible: Vec<usize> = capacities
        .iter()
        .enumerate()
        .filter_map(|(index, capacity)| (*capacity > 0).then_some(index))
        .collect();
    if eligible.is_empty() || count == 0 {
        return allocation;
    }

    let mut rng = rng_for(seed, BodyPath::Star, GenerationStage::MoonHostOrder);
    let start = usize::from(rng.random_range(0..eligible.len() as u8));
    let mut remaining = count;
    for _ in 0..MAX_MOONS_PER_PLANET {
        for offset in 0..eligible.len() {
            let planet_index = eligible[(start + offset) % eligible.len()];
            if allocation[planet_index] < capacities[planet_index] {
                allocation[planet_index] += 1;
                remaining -= 1;
                if remaining == 0 {
                    return allocation;
                }
            }
        }
    }
    allocation
}

fn moon_orbit_axis(
    bounds: MoonOrbitBounds,
    count: u8,
    moon_index: u8,
    rng: &mut ChaCha8Rng,
) -> f64 {
    let log_min = bounds.inner_m.ln();
    let log_step = (bounds.outer_m.ln() - bounds.inner_m.ln()) / (f64::from(count) + 1.0);
    let jitter = rng.random_range(-PLANET_ORBIT_JITTER_FRACTION..=PLANET_ORBIT_JITTER_FRACTION);
    (log_min + (f64::from(moon_index) + 1.0 + jitter) * log_step).exp()
}

fn orbit_elements(
    semi_major_axis_m: f64,
    eccentricity: f64,
    inclination_rad: f64,
    longitude_ascending_node_rad: f64,
    argument_of_periapsis_rad: f64,
    mean_anomaly_at_epoch_rad: f64,
) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        argument_of_periapsis_rad,
        mean_anomaly_at_epoch_rad,
    }
}

fn mass_from_radius_and_density(radius_m: f64, density_kg_m3: f64) -> f64 {
    (4.0 / 3.0) * std::f64::consts::PI * radius_m.powi(3) * density_kg_m3
}

fn ensure_positive_finite(name: &'static str, value: f64) -> Result<(), GenerationError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(GenerationError::InvalidDerivedValue(name))
    }
}

fn sample_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

fn sample_log_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    (rng.random_range(range.min.ln()..=range.max.ln())).exp()
}

fn sample_count(rng: &mut ChaCha8Rng, range: CountRange) -> u8 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

fn rng_for(seed: u64, path: BodyPath, stage: GenerationStage) -> ChaCha8Rng {
    let seed_bytes = seed.to_le_bytes();
    let mut expanded_seed = [0_u8; 32];
    for chunk in expanded_seed.chunks_exact_mut(seed_bytes.len()) {
        chunk.copy_from_slice(&seed_bytes);
    }

    let path_key = match path {
        BodyPath::Star => 0,
        BodyPath::Planet { index } => (1_u64 << 32) | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => (2_u64 << 32) | (u64::from(planet_index) << 16) | u64::from(moon_index),
    };
    let stream = (u64::from(stage as u8) << 56) | path_key;
    let mut rng = ChaCha8Rng::from_seed(expanded_seed);
    rng.set_stream(stream);
    rng
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_stable_and_independent_by_stage_and_body_path() {
        let mut first = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        let first_sample: u64 = first.random();

        let mut unrelated = rng_for(
            42,
            BodyPath::Moon {
                planet_index: 1,
                moon_index: 0,
            },
            GenerationStage::MoonPhysical,
        );
        let _: u64 = unrelated.random();

        let mut repeated = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        assert_eq!(first_sample, repeated.random::<u64>());

        let mut other_stage = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetPhysical,
        );
        assert_ne!(first_sample, other_stage.random::<u64>());
    }
}
