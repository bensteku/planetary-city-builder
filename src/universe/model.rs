use std::{fmt, str::FromStr};

use bevy::prelude::Component;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const GENERATION_VERSION: u32 = 3;

pub const ASTRONOMICAL_UNIT_M: f64 = 149_597_870_700.0;
pub const SOLAR_MASS_KG: f64 = 1.988_47e30;
pub const SOLAR_RADIUS_M: f64 = 6.957e8;
pub const EARTH_MASS_KG: f64 = 5.972_2e24;
pub const EARTH_RADIUS_M: f64 = 6.371e6;
pub const GRAVITATIONAL_CONSTANT: f64 = 6.674_30e-11;

pub const MAX_PLANETS: u8 = 12;
pub const MAX_MOONS_PER_PLANET: u8 = 4;
pub const MAX_MOONS_PER_SYSTEM: u8 = 16;
pub const MIN_PLANET_SPACING_RATIO: f64 = 1.30;
pub const MOON_SPACING_RATIO: f64 = 1.25;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SystemId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BodyPath {
    Star,
    Planet { index: u8 },
    Moon { planet_index: u8, moon_index: u8 },
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BodyId {
    pub system: SystemId,
    pub path: BodyPath,
}

impl BodyId {
    pub const fn star(system: SystemId) -> Self {
        Self {
            system,
            path: BodyPath::Star,
        }
    }

    pub const fn planet(system: SystemId, index: u8) -> Self {
        Self {
            system,
            path: BodyPath::Planet { index },
        }
    }

    pub const fn moon(system: SystemId, planet_index: u8, moon_index: u8) -> Self {
        Self {
            system,
            path: BodyPath::Moon {
                planet_index,
                moon_index,
            },
        }
    }
}

impl fmt::Display for BodyId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.path {
            BodyPath::Star => write!(formatter, "system-{}/star", self.system.0),
            BodyPath::Planet { index } => {
                write!(formatter, "system-{}/planet-{index}", self.system.0)
            }
            BodyPath::Moon {
                planet_index,
                moon_index,
            } => write!(
                formatter,
                "system-{}/planet-{planet_index}/moon-{moon_index}",
                self.system.0
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseBodyIdError;

impl fmt::Display for ParseBodyIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid body id; expected system-N/star, system-N/planet-N, or system-N/planet-N/moon-N")
    }
}

impl std::error::Error for ParseBodyIdError {}

impl FromStr for BodyId {
    type Err = ParseBodyIdError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split('/');
        let system = parts
            .next()
            .and_then(|part| part.strip_prefix("system-"))
            .and_then(|number| number.parse::<u64>().ok())
            .map(SystemId)
            .ok_or(ParseBodyIdError)?;
        let path = parts.next().ok_or(ParseBodyIdError)?;

        let body_id = if path == "star" {
            Self::star(system)
        } else if let Some(planet_index) = path
            .strip_prefix("planet-")
            .and_then(|number| number.parse::<u8>().ok())
        {
            match parts.next() {
                None => Self::planet(system, planet_index),
                Some(moon) => {
                    let moon_index = moon
                        .strip_prefix("moon-")
                        .and_then(|number| number.parse::<u8>().ok())
                        .ok_or(ParseBodyIdError)?;
                    if parts.next().is_some() {
                        return Err(ParseBodyIdError);
                    }
                    Self::moon(system, planet_index, moon_index)
                }
            }
        } else {
            return Err(ParseBodyIdError);
        };

        if parts.next().is_some() {
            return Err(ParseBodyIdError);
        }
        Ok(body_id)
    }
}

impl Serialize for BodyId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BodyId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyKind {
    Star,
    RockyPlanet,
    GasGiant,
    RockyMoon,
    IcyMoon,
}

impl BodyKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Star => "star",
            Self::RockyPlanet => "rocky-planet",
            Self::GasGiant => "gas-giant",
            Self::RockyMoon => "rocky-moon",
            Self::IcyMoon => "icy-moon",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitElements {
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    /// Inclination from the shared system reference plane (XY), in radians.
    pub inclination_rad: f64,
    /// Ascending-node longitude measured in the shared system reference plane, in radians.
    pub longitude_ascending_node_rad: f64,
    pub argument_of_periapsis_rad: f64,
    pub mean_anomaly_at_epoch_rad: f64,
}

impl OrbitElements {
    pub fn period_s(self, parent_mass_kg: f64, orbiting_mass_kg: f64) -> f64 {
        let total_mass_kg = parent_mass_kg + orbiting_mass_kg;
        std::f64::consts::TAU
            * (self.semi_major_axis_m.powi(3) / (GRAVITATIONAL_CONSTANT * total_mass_kg)).sqrt()
    }
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct BodyRecord {
    pub id: BodyId,
    pub parent: Option<BodyId>,
    pub kind: BodyKind,
    pub mass_kg: f64,
    pub radius_m: f64,
    pub orbit: Option<OrbitElements>,
}

impl BodyRecord {
    pub fn surface_gravity_m_s2(&self) -> f64 {
        GRAVITATIONAL_CONSTANT * self.mass_kg / self.radius_m.powi(2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueRange {
    pub min: f64,
    pub max: f64,
}

impl ValueRange {
    pub const fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }

    pub fn contains(self, value: f64) -> bool {
        value >= self.min && value <= self.max
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CountRange {
    pub min: u8,
    pub max: u8,
}

impl CountRange {
    pub const fn new(min: u8, max: u8) -> Self {
        Self { min, max }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenerationConfig {
    pub planet_count: CountRange,
    pub moon_count: CountRange,
    pub star_mass_kg: ValueRange,
    pub planet_orbit_radius_m: ValueRange,
    pub planet_eccentricity: ValueRange,
    /// Planetary orbital inclination relative to the system ecliptic, in radians.
    pub planet_inclination_rad: ValueRange,
    pub rocky_planet_radius_m: ValueRange,
    pub rocky_planet_density_kg_m3: ValueRange,
    pub gas_giant_radius_m: ValueRange,
    pub gas_giant_density_kg_m3: ValueRange,
    pub moon_radius_m: ValueRange,
    pub moon_density_kg_m3: ValueRange,
    pub moon_eccentricity: ValueRange,
    pub gas_giant_probability: f64,
    pub icy_moon_probability: f64,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            planet_count: CountRange::new(4, 8),
            moon_count: CountRange::new(1, 4),
            star_mass_kg: ValueRange::new(0.75 * SOLAR_MASS_KG, 1.25 * SOLAR_MASS_KG),
            planet_orbit_radius_m: ValueRange::new(
                0.3 * ASTRONOMICAL_UNIT_M,
                30.0 * ASTRONOMICAL_UNIT_M,
            ),
            planet_eccentricity: ValueRange::new(0.01, 0.07),
            planet_inclination_rad: ValueRange::new(0.0, 2.0_f64.to_radians()),
            rocky_planet_radius_m: ValueRange::new(0.5 * EARTH_RADIUS_M, 2.0 * EARTH_RADIUS_M),
            rocky_planet_density_kg_m3: ValueRange::new(3_000.0, 8_000.0),
            gas_giant_radius_m: ValueRange::new(4.0 * EARTH_RADIUS_M, 12.0 * EARTH_RADIUS_M),
            gas_giant_density_kg_m3: ValueRange::new(500.0, 2_500.0),
            moon_radius_m: ValueRange::new(0.1 * EARTH_RADIUS_M, 0.45 * EARTH_RADIUS_M),
            moon_density_kg_m3: ValueRange::new(2_000.0, 5_500.0),
            moon_eccentricity: ValueRange::new(0.01, 0.07),
            gas_giant_probability: 0.25,
            icy_moon_probability: 0.4,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GenerationConfigError {
    InvalidCountRange {
        name: &'static str,
        min: u8,
        max: u8,
    },
    CountExceedsLimit {
        name: &'static str,
        value: u8,
        limit: u8,
    },
    InvalidValueRange {
        name: &'static str,
    },
    InvalidProbability {
        name: &'static str,
    },
    InvalidEccentricityRange {
        name: &'static str,
    },
    InvalidInclinationRange,
    PlanetsRequiredForMoons,
    PlanetOrbitsCannotMeetSpacing,
}

impl fmt::Display for GenerationConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCountRange { name, min, max } => {
                write!(formatter, "{name} count range is invalid: {min}..={max}")
            }
            Self::CountExceedsLimit { name, value, limit } => {
                write!(formatter, "{name} count {value} exceeds the limit {limit}")
            }
            Self::InvalidValueRange { name } => {
                write!(
                    formatter,
                    "{name} range must be finite, positive, and ordered"
                )
            }
            Self::InvalidProbability { name } => {
                write!(formatter, "{name} probability must be finite and in [0, 1]")
            }
            Self::InvalidEccentricityRange { name } => write!(
                formatter,
                "{name} eccentricity range must be finite, ordered, and within [0, 1)"
            ),
            Self::InvalidInclinationRange => write!(
                formatter,
                "planet inclination range must be finite, ordered, and within [0, pi] radians"
            ),
            Self::PlanetsRequiredForMoons => {
                write!(
                    formatter,
                    "a positive minimum moon count requires at least one planet"
                )
            }
            Self::PlanetOrbitsCannotMeetSpacing => write!(
                formatter,
                "the orbit range is too narrow for the maximum planet count and spacing rule"
            ),
        }
    }
}

impl std::error::Error for GenerationConfigError {}

impl GenerationConfig {
    pub fn validate(&self) -> Result<(), GenerationConfigError> {
        validate_count("planet", self.planet_count, MAX_PLANETS)?;
        validate_count("moon", self.moon_count, MAX_MOONS_PER_SYSTEM)?;

        if self.moon_count.min > 0 && self.planet_count.min == 0 {
            return Err(GenerationConfigError::PlanetsRequiredForMoons);
        }

        validate_value_range("star mass", self.star_mass_kg)?;
        validate_value_range("planet orbit", self.planet_orbit_radius_m)?;
        validate_eccentricity_range("planet", self.planet_eccentricity)?;
        validate_inclination_range(self.planet_inclination_rad)?;
        validate_value_range("rocky planet radius", self.rocky_planet_radius_m)?;
        validate_value_range("rocky planet density", self.rocky_planet_density_kg_m3)?;
        validate_value_range("gas giant radius", self.gas_giant_radius_m)?;
        validate_value_range("gas giant density", self.gas_giant_density_kg_m3)?;
        validate_value_range("moon radius", self.moon_radius_m)?;
        validate_value_range("moon density", self.moon_density_kg_m3)?;
        validate_eccentricity_range("moon", self.moon_eccentricity)?;
        validate_probability("gas giant", self.gas_giant_probability)?;
        validate_probability("icy moon", self.icy_moon_probability)?;

        if self.planet_count.max > 1 {
            let log_step = (self.planet_orbit_radius_m.max.ln()
                - self.planet_orbit_radius_m.min.ln())
                / (f64::from(self.planet_count.max) + 1.0);
            let smallest_jittered_gap = 0.8 * log_step;
            let required_axis_ratio = MIN_PLANET_SPACING_RATIO
                * (1.0 + self.planet_eccentricity.max)
                / (1.0 - self.planet_eccentricity.max);
            if !required_axis_ratio.is_finite() || smallest_jittered_gap < required_axis_ratio.ln()
            {
                return Err(GenerationConfigError::PlanetOrbitsCannotMeetSpacing);
            }
        }

        Ok(())
    }
}

fn validate_count(
    name: &'static str,
    range: CountRange,
    limit: u8,
) -> Result<(), GenerationConfigError> {
    if range.min > range.max {
        return Err(GenerationConfigError::InvalidCountRange {
            name,
            min: range.min,
            max: range.max,
        });
    }
    if range.max > limit {
        return Err(GenerationConfigError::CountExceedsLimit {
            name,
            value: range.max,
            limit,
        });
    }
    Ok(())
}

fn validate_value_range(
    name: &'static str,
    range: ValueRange,
) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min <= 0.0
        || range.min > range.max
        || !(range.max - range.min).is_finite()
    {
        return Err(GenerationConfigError::InvalidValueRange { name });
    }
    Ok(())
}

fn validate_probability(name: &'static str, probability: f64) -> Result<(), GenerationConfigError> {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(GenerationConfigError::InvalidProbability { name });
    }
    Ok(())
}

fn validate_eccentricity_range(
    name: &'static str,
    range: ValueRange,
) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min < 0.0
        || range.min > range.max
        || range.max >= 1.0
    {
        return Err(GenerationConfigError::InvalidEccentricityRange { name });
    }
    Ok(())
}

fn validate_inclination_range(range: ValueRange) -> Result<(), GenerationConfigError> {
    if !range.min.is_finite()
        || !range.max.is_finite()
        || range.min < 0.0
        || range.min > range.max
        || range.max > std::f64::consts::PI
    {
        return Err(GenerationConfigError::InvalidInclinationRange);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedSystem {
    pub id: SystemId,
    pub seed: u64,
    pub generator_version: u32,
    pub config: GenerationConfig,
    /// Canonical order is star, then each planet and its moons in slot order.
    pub bodies: Vec<BodyRecord>,
}
