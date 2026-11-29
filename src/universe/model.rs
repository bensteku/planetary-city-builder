use std::{fmt, str::FromStr};

use bevy::prelude::Component;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const GENERATION_VERSION: u32 = 6;

pub const ASTRONOMICAL_UNIT_M: f64 = 149_597_870_700.0;
pub const SOLAR_MASS_KG: f64 = 1.988_47e30;
pub const SOLAR_RADIUS_M: f64 = 6.957e8;
pub const EARTH_MASS_KG: f64 = 5.972_2e24;
pub const EARTH_RADIUS_M: f64 = 6.371e6;
pub const GRAVITATIONAL_CONSTANT: f64 = 6.674_30e-11;
pub const SOLAR_LUMINOSITY_W: f64 = 3.828e26;

/// Deliberately broad numerical limits; astronomical plausibility is left to generation profiles.
pub const MAX_BODY_MASS_KG: f64 = 1.0e100;
pub const MAX_BODY_RADIUS_M: f64 = 1.0e29;
pub const MIN_BODY_RADIUS_M: f64 = 1.0e-20;
pub const MIN_ORBIT_SEMI_MAJOR_AXIS_M: f64 = 1.0e-6;
pub const MAX_ORBIT_SEMI_MAJOR_AXIS_M: f64 = 1.0e40;
pub const MIN_AUTHORED_ORBITAL_RATE_RAD_S: f64 = 1.0e-20;
pub const MAX_AUTHORED_ORBITAL_RATE_RAD_S: f64 = 1.0e12;
pub const MAX_SPIN_RATE_RAD_S: f64 = 1.0e12;
const MAX_GENERATED_STAR_MASS_KG: f64 = 1.0e50;
const MAX_GENERATED_DENSITY_KG_M3: f64 = 1.0e12;

pub const MAX_PLANETS: u8 = 12;
pub const MAX_STARS: u8 = 3;
pub const MAX_MOONS_PER_PLANET: u8 = 4;
pub const MAX_MOONS_PER_SYSTEM: u8 = 16;
pub const MIN_PLANET_SPACING_RATIO: f64 = 1.30;
pub const MOON_SPACING_RATIO: f64 = 1.25;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SystemId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BodyPath {
    Star,
    StarCompanion { index: u8 },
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

    pub const fn star_companion(system: SystemId, index: u8) -> Self {
        Self {
            system,
            path: BodyPath::StarCompanion { index },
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
            BodyPath::StarCompanion { index } => {
                write!(formatter, "system-{}/star-{index}", self.system.0)
            }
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
        } else if let Some(index) = path
            .strip_prefix("star-")
            .and_then(|number| number.parse::<u8>().ok())
        {
            if index == 0 || index >= MAX_STARS {
                return Err(ParseBodyIdError);
            }
            Self::star_companion(system, index)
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct OrbitElements {
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    /// Inclination from the shared system reference plane (XY), in radians.
    pub inclination_rad: f64,
    /// Ascending-node longitude measured in the shared system reference plane, in radians.
    pub longitude_ascending_node_rad: f64,
    pub argument_of_periapsis_rad: f64,
    pub mean_anomaly_at_epoch_rad: f64,
    /// Optional explicit override. `None` derives the rate from Kepler's third law.
    #[serde(default)]
    pub mean_motion_override_rad_s: Option<f64>,
}

impl OrbitElements {
    pub fn is_valid(self) -> bool {
        self.semi_major_axis_m.is_finite()
            && self.semi_major_axis_m >= MIN_ORBIT_SEMI_MAJOR_AXIS_M
            && self.semi_major_axis_m <= MAX_ORBIT_SEMI_MAJOR_AXIS_M
            && self.eccentricity.is_finite()
            && (0.0..1.0).contains(&self.eccentricity)
            && self.inclination_rad.is_finite()
            && self.longitude_ascending_node_rad.is_finite()
            && self.argument_of_periapsis_rad.is_finite()
            && self.mean_anomaly_at_epoch_rad.is_finite()
            && self.mean_motion_override_rad_s.is_none_or(|rate| {
                rate.is_finite()
                    && (MIN_AUTHORED_ORBITAL_RATE_RAD_S..=MAX_AUTHORED_ORBITAL_RATE_RAD_S)
                        .contains(&rate)
            })
    }

    pub fn mean_motion_rad_s(self, parent_mass_kg: f64, orbiting_mass_kg: f64) -> f64 {
        self.mean_motion_for_total_mass(parent_mass_kg + orbiting_mass_kg)
    }

    pub fn mean_motion_for_total_mass(self, total_mass_kg: f64) -> f64 {
        self.mean_motion_override_rad_s.unwrap_or_else(|| {
            (GRAVITATIONAL_CONSTANT * total_mass_kg / self.semi_major_axis_m.powi(3)).sqrt()
        })
    }

    pub fn period_s(self, parent_mass_kg: f64, orbiting_mass_kg: f64) -> f64 {
        self.period_with_total_mass_s(parent_mass_kg + orbiting_mass_kg)
    }

    pub fn period_with_total_mass_s(self, total_mass_kg: f64) -> f64 {
        std::f64::consts::TAU / self.mean_motion_for_total_mass(total_mass_kg)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SpinState {
    /// Unit spin-pole vector in the system reference frame.
    pub pole_system: [f64; 3],
    /// Signed spin rate around the body's local +Z axis.
    pub angular_speed_rad_s: f64,
    /// Prime-meridian phase at simulation time zero, in radians.
    pub phase_at_epoch_rad: f64,
}

impl Default for SpinState {
    fn default() -> Self {
        Self {
            pole_system: [0.0, 0.0, 1.0],
            angular_speed_rad_s: 0.0,
            phase_at_epoch_rad: 0.0,
        }
    }
}

impl SpinState {
    pub fn is_valid(self) -> bool {
        let [x, y, z] = self.pole_system;
        let pole_length_squared = x * x + y * y + z * z;
        pole_length_squared.is_finite()
            && (pole_length_squared - 1.0).abs() <= 1.0e-9
            && self.angular_speed_rad_s.is_finite()
            && self.angular_speed_rad_s.abs() <= MAX_SPIN_RATE_RAD_S
            && self.phase_at_epoch_rad.is_finite()
    }

    pub fn orientation_at_seconds(self, time_s: f64) -> Option<bevy::math::DQuat> {
        if !self.is_valid() || !time_s.is_finite() {
            return None;
        }
        let [x, y, z] = self.pole_system;
        let pole = bevy::math::DVec3::new(x, y, z);
        let alignment = bevy::math::DQuat::from_rotation_arc(bevy::math::DVec3::Z, pole);
        let phase_delta = if self.angular_speed_rad_s == 0.0 {
            0.0
        } else {
            let cycle_seconds = std::f64::consts::TAU / self.angular_speed_rad_s.abs();
            (time_s.rem_euclid(cycle_seconds) * self.angular_speed_rad_s)
                .rem_euclid(std::f64::consts::TAU)
        };
        let phase = (self.phase_at_epoch_rad + phase_delta).rem_euclid(std::f64::consts::TAU);
        Some(alignment * bevy::math::DQuat::from_rotation_z(phase))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct OrbitalFrameId {
    pub system: SystemId,
    pub index: u8,
}

impl fmt::Display for OrbitalFrameId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "system-{}/frame-{}", self.system.0, self.index)
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct OrbitalFrameRecord {
    pub id: OrbitalFrameId,
    pub parent_frame: Option<OrbitalFrameId>,
    pub mass_kg: f64,
    /// Relative Keplerian orbit of this frame's two barycentric children, if paired.
    pub relative_orbit: Option<OrbitElements>,
    pub relative_orbit_is_override: bool,
    /// Orbit of this frame's barycenter around its parent frame.
    pub orbit: Option<OrbitElements>,
    pub orbit_is_override: bool,
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct BodyRecord {
    pub id: BodyId,
    pub parent: Option<BodyId>,
    /// Structural barycenter parent; mutually exclusive with `parent`.
    pub parent_frame: Option<OrbitalFrameId>,
    pub kind: BodyKind,
    pub mass_kg: f64,
    pub radius_m: f64,
    /// Present only for stars. Main-sequence defaults are correlated with mass.
    pub luminosity_w: Option<f64>,
    pub luminosity_is_override: bool,
    pub radius_is_override: bool,
    pub mass_is_override: bool,
    pub spin: SpinState,
    pub spin_is_override: bool,
    pub orbit: Option<OrbitElements>,
    pub orbit_is_override: bool,
}

impl BodyRecord {
    pub fn surface_gravity_m_s2(&self) -> f64 {
        GRAVITATIONAL_CONSTANT * self.mass_kg / self.radius_m.powi(2)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CountRange {
    pub min: u8,
    pub max: u8,
}

impl CountRange {
    pub const fn new(min: u8, max: u8) -> Self {
        Self { min, max }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct GenerationProfileWeights {
    pub solar_like: f64,
    pub compact_rocky: f64,
    pub giant_rich: f64,
    pub multiple_star: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GasGiantAppearanceSettings {
    /// Bias from mostly Solar-System-inspired colors (0) to broadly stylized palettes (1).
    /// This also raises the default chance of a marbled cloud-flow style.
    pub whimsy: f64,
    /// Optional exact per-gas-giant chance for the marbled appearance style.
    /// When omitted, the chance rises from 8% at whimsy 0 to 50% at whimsy 1.
    pub marbled_style_probability: Option<f64>,
    /// Optional system-wide sRGB overrides. `None` leaves the color generation-driven.
    pub base_color_srgb: Option<[f32; 3]>,
    pub band_color_srgb: Option<[f32; 3]>,
    pub storm_color_srgb: Option<[f32; 3]>,
}

impl Default for GasGiantAppearanceSettings {
    fn default() -> Self {
        Self {
            whimsy: 0.0,
            marbled_style_probability: None,
            base_color_srgb: None,
            band_color_srgb: None,
            storm_color_srgb: None,
        }
    }
}

impl Default for GenerationProfileWeights {
    fn default() -> Self {
        Self {
            solar_like: 1.0,
            compact_rocky: 0.0,
            giant_rich: 0.0,
            multiple_star: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerationOverrides {
    pub star_count: Option<CountRange>,
    pub planet_count: Option<CountRange>,
    pub moon_count: Option<CountRange>,
    pub star_mass_kg: Option<ValueRange>,
    /// Multipliers on the mass-derived main-sequence radius and luminosity.
    pub star_radius_multiplier: Option<ValueRange>,
    pub star_luminosity_multiplier: Option<ValueRange>,
    pub planet_orbit_radius_m: Option<ValueRange>,
    pub planet_eccentricity: Option<ValueRange>,
    pub planet_inclination_rad: Option<ValueRange>,
    pub rocky_planet_radius_m: Option<ValueRange>,
    pub rocky_planet_density_kg_m3: Option<ValueRange>,
    pub gas_giant_radius_m: Option<ValueRange>,
    pub gas_giant_density_kg_m3: Option<ValueRange>,
    pub moon_radius_m: Option<ValueRange>,
    pub moon_density_kg_m3: Option<ValueRange>,
    pub moon_eccentricity: Option<ValueRange>,
    pub binary_separation_m: Option<ValueRange>,
    pub outer_companion_separation_m: Option<ValueRange>,
    pub star_spin_period_s: Option<ValueRange>,
    pub rocky_planet_spin_period_s: Option<ValueRange>,
    pub gas_giant_spin_period_s: Option<ValueRange>,
    pub moon_spin_period_s: Option<ValueRange>,
    /// Allowed pole-tilt support. Sampling favors small tilts and rare outliers.
    pub body_spin_tilt_rad: Option<ValueRange>,
    pub gas_giant_probability: Option<f64>,
    pub icy_moon_probability: Option<f64>,
    /// Per-moon chance of generating a synchronous spin state.
    pub moon_tidal_lock_probability: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerationConfig {
    pub profile_weights: GenerationProfileWeights,
    pub overrides: GenerationOverrides,
    pub gas_giant_appearance: GasGiantAppearanceSettings,
}

impl Default for GenerationConfig {
    fn default() -> Self {
        Self {
            profile_weights: GenerationProfileWeights::default(),
            overrides: GenerationOverrides::default(),
            gas_giant_appearance: GasGiantAppearanceSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ResolvedGenerationConfig {
    /// Normalized profile weights used to blend the distributions below.
    pub profile_weights: GenerationProfileWeights,
    /// Deterministic render-generation controls, kept separate from physical RNG streams.
    pub gas_giant_appearance: GasGiantAppearanceSettings,
    pub star_count: CountRange,
    pub planet_count: CountRange,
    pub moon_count: CountRange,
    pub star_mass_kg: ValueRange,
    pub star_radius_multiplier: ValueRange,
    pub star_luminosity_multiplier: ValueRange,
    pub planet_orbit_radius_m: ValueRange,
    pub planet_eccentricity: ValueRange,
    pub planet_inclination_rad: ValueRange,
    pub rocky_planet_radius_m: ValueRange,
    pub rocky_planet_density_kg_m3: ValueRange,
    pub gas_giant_radius_m: ValueRange,
    pub gas_giant_density_kg_m3: ValueRange,
    pub moon_radius_m: ValueRange,
    pub moon_density_kg_m3: ValueRange,
    pub moon_eccentricity: ValueRange,
    pub binary_separation_m: ValueRange,
    pub outer_companion_separation_m: ValueRange,
    pub star_spin_period_s: ValueRange,
    pub rocky_planet_spin_period_s: ValueRange,
    pub gas_giant_spin_period_s: ValueRange,
    /// Spin-period range used for generated moons that are not synchronous.
    pub moon_spin_period_s: ValueRange,
    pub body_spin_tilt_rad: ValueRange,
    pub gas_giant_probability: f64,
    pub icy_moon_probability: f64,
    /// Per-moon chance of generating a synchronous spin state.
    pub moon_tidal_lock_probability: f64,
    pub star_count_probabilities: [f64; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GenerationConfigError {
    InvalidProfileWeights,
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
    InvalidAppearanceSetting {
        name: &'static str,
    },
    InvalidEccentricityRange {
        name: &'static str,
    },
    InvalidInclinationRange,
    PlanetsRequiredForMoons,
    StarsRequired,
    PlanetOrbitsCannotMeetSpacing,
}

impl fmt::Display for GenerationConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfileWeights => write!(
                formatter,
                "generation profile weights must be finite, nonnegative, and have a positive sum"
            ),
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
            Self::InvalidAppearanceSetting { name } => {
                write!(formatter, "gas giant appearance setting {name} is invalid")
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
            Self::StarsRequired => write!(formatter, "at least one star must be generated"),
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
        self.resolve().map(|_| ())
    }

    pub fn resolve(&self) -> Result<ResolvedGenerationConfig, GenerationConfigError> {
        let weights = [
            self.profile_weights.solar_like,
            self.profile_weights.compact_rocky,
            self.profile_weights.giant_rich,
            self.profile_weights.multiple_star,
        ];
        let total_weight: f64 = weights.iter().sum();
        if weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight < 0.0)
            || !total_weight.is_finite()
            || total_weight <= 0.0
        {
            return Err(GenerationConfigError::InvalidProfileWeights);
        }
        let weights = weights.map(|weight| weight / total_weight);
        let normalized_profile_weights = GenerationProfileWeights {
            solar_like: weights[0],
            compact_rocky: weights[1],
            giant_rich: weights[2],
            multiple_star: weights[3],
        };
        validate_gas_giant_appearance(self.gas_giant_appearance)?;
        let profiles = [
            profile_tendencies(GenerationProfile::SolarLike),
            profile_tendencies(GenerationProfile::CompactRocky),
            profile_tendencies(GenerationProfile::GiantRich),
            profile_tendencies(GenerationProfile::MultipleStar),
        ];
        let blend_range_log = |select: fn(&ProfileTendencies) -> ValueRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min_log = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.min.ln())
                .sum::<f64>();
            let max_log = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.max.ln())
                .sum::<f64>();
            ValueRange::new(min_log.exp(), max_log.exp())
        };
        let blend_range_linear = |select: fn(&ProfileTendencies) -> ValueRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.min)
                .sum();
            let max = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * range.max)
                .sum();
            ValueRange::new(min, max)
        };
        let blend_count = |select: fn(&ProfileTendencies) -> CountRange| {
            let selected = profiles.map(|profile| select(&profile));
            let min = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * f64::from(range.min))
                .sum::<f64>()
                .round() as u8;
            let max = weights
                .iter()
                .zip(selected.iter())
                .map(|(weight, range)| weight * f64::from(range.max))
                .sum::<f64>()
                .round() as u8;
            CountRange::new(min.min(max), max.max(min))
        };
        let blend_probability = |select: fn(&ProfileTendencies) -> f64| {
            weights
                .iter()
                .zip(profiles.iter())
                .map(|(weight, profile)| weight * select(profile))
                .sum::<f64>()
        };
        let star_count_probabilities = std::array::from_fn(|index| {
            weights
                .iter()
                .zip(profiles.iter())
                .map(|(weight, profile)| weight * profile.star_count_probabilities[index])
                .sum()
        });
        let overrides = &self.overrides;
        let resolved = ResolvedGenerationConfig {
            profile_weights: normalized_profile_weights,
            gas_giant_appearance: self.gas_giant_appearance,
            star_count: overrides
                .star_count
                .unwrap_or_else(|| blend_count(|profile| profile.star_count)),
            planet_count: overrides
                .planet_count
                .unwrap_or_else(|| blend_count(|profile| profile.planet_count)),
            moon_count: overrides
                .moon_count
                .unwrap_or_else(|| blend_count(|profile| profile.moon_count)),
            star_mass_kg: overrides
                .star_mass_kg
                .unwrap_or_else(|| blend_range_log(|profile| profile.star_mass_kg)),
            star_radius_multiplier: overrides
                .star_radius_multiplier
                .unwrap_or(ValueRange::new(1.0, 1.0)),
            star_luminosity_multiplier: overrides
                .star_luminosity_multiplier
                .unwrap_or(ValueRange::new(1.0, 1.0)),
            planet_orbit_radius_m: overrides
                .planet_orbit_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.planet_orbit_radius_m)),
            planet_eccentricity: overrides
                .planet_eccentricity
                .unwrap_or_else(|| blend_range_linear(|profile| profile.planet_eccentricity)),
            planet_inclination_rad: overrides
                .planet_inclination_rad
                .unwrap_or_else(|| blend_range_linear(|profile| profile.planet_inclination_rad)),
            rocky_planet_radius_m: overrides
                .rocky_planet_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_radius_m)),
            rocky_planet_density_kg_m3: overrides
                .rocky_planet_density_kg_m3
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_density_kg_m3)),
            gas_giant_radius_m: overrides
                .gas_giant_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_radius_m)),
            gas_giant_density_kg_m3: overrides
                .gas_giant_density_kg_m3
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_density_kg_m3)),
            moon_radius_m: overrides
                .moon_radius_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.moon_radius_m)),
            moon_density_kg_m3: overrides
                .moon_density_kg_m3
                .unwrap_or_else(|| blend_range_log(|profile| profile.moon_density_kg_m3)),
            moon_eccentricity: overrides
                .moon_eccentricity
                .unwrap_or_else(|| blend_range_linear(|profile| profile.moon_eccentricity)),
            binary_separation_m: overrides
                .binary_separation_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.binary_separation_m)),
            outer_companion_separation_m: overrides
                .outer_companion_separation_m
                .unwrap_or_else(|| blend_range_log(|profile| profile.outer_companion_separation_m)),
            star_spin_period_s: overrides
                .star_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.star_spin_period_s)),
            rocky_planet_spin_period_s: overrides
                .rocky_planet_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.rocky_planet_spin_period_s)),
            gas_giant_spin_period_s: overrides
                .gas_giant_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.gas_giant_spin_period_s)),
            moon_spin_period_s: overrides
                .moon_spin_period_s
                .unwrap_or_else(|| blend_range_log(|profile| profile.moon_spin_period_s)),
            body_spin_tilt_rad: overrides
                .body_spin_tilt_rad
                .unwrap_or_else(|| blend_range_linear(|profile| profile.body_spin_tilt_rad)),
            gas_giant_probability: overrides
                .gas_giant_probability
                .unwrap_or_else(|| blend_probability(|profile| profile.gas_giant_probability)),
            icy_moon_probability: overrides
                .icy_moon_probability
                .unwrap_or_else(|| blend_probability(|profile| profile.icy_moon_probability)),
            moon_tidal_lock_probability: overrides.moon_tidal_lock_probability.unwrap_or_else(
                || blend_probability(|profile| profile.moon_tidal_lock_probability),
            ),
            star_count_probabilities,
        };

        validate_count("star", resolved.star_count, MAX_STARS)?;
        if resolved.star_count.min == 0 {
            return Err(GenerationConfigError::StarsRequired);
        }
        validate_count("planet", resolved.planet_count, MAX_PLANETS)?;
        validate_count("moon", resolved.moon_count, MAX_MOONS_PER_SYSTEM)?;

        if resolved.moon_count.min > 0 && resolved.planet_count.min == 0 {
            return Err(GenerationConfigError::PlanetsRequiredForMoons);
        }

        validate_value_range("star mass", resolved.star_mass_kg)?;
        validate_value_range("planet orbit", resolved.planet_orbit_radius_m)?;
        validate_eccentricity_range("planet", resolved.planet_eccentricity)?;
        validate_inclination_range(resolved.planet_inclination_rad)?;
        validate_value_range("rocky planet radius", resolved.rocky_planet_radius_m)?;
        validate_value_range("rocky planet density", resolved.rocky_planet_density_kg_m3)?;
        validate_value_range("gas giant radius", resolved.gas_giant_radius_m)?;
        validate_value_range("gas giant density", resolved.gas_giant_density_kg_m3)?;
        validate_value_range("moon radius", resolved.moon_radius_m)?;
        validate_value_range("moon density", resolved.moon_density_kg_m3)?;
        validate_eccentricity_range("moon", resolved.moon_eccentricity)?;
        validate_value_range("binary separation", resolved.binary_separation_m)?;
        validate_value_range(
            "outer companion separation",
            resolved.outer_companion_separation_m,
        )?;
        validate_value_range("star spin period", resolved.star_spin_period_s)?;
        validate_value_range(
            "rocky planet spin period",
            resolved.rocky_planet_spin_period_s,
        )?;
        validate_value_range("gas giant spin period", resolved.gas_giant_spin_period_s)?;
        validate_value_range("moon spin period", resolved.moon_spin_period_s)?;
        validate_inclination_range(resolved.body_spin_tilt_rad)?;
        validate_probability("gas giant", resolved.gas_giant_probability)?;
        validate_probability("icy moon", resolved.icy_moon_probability)?;
        validate_probability("moon tidal lock", resolved.moon_tidal_lock_probability)?;

        validate_range_bounds(
            "star mass",
            resolved.star_mass_kg,
            f64::MIN_POSITIVE,
            MAX_GENERATED_STAR_MASS_KG,
        )?;
        validate_value_range("star radius multiplier", resolved.star_radius_multiplier)?;
        validate_value_range(
            "star luminosity multiplier",
            resolved.star_luminosity_multiplier,
        )?;
        validate_range_bounds(
            "planet orbit",
            resolved.planet_orbit_radius_m,
            MIN_ORBIT_SEMI_MAJOR_AXIS_M,
            MAX_ORBIT_SEMI_MAJOR_AXIS_M,
        )?;
        for (name, range) in [
            ("rocky planet radius", resolved.rocky_planet_radius_m),
            ("gas giant radius", resolved.gas_giant_radius_m),
            ("moon radius", resolved.moon_radius_m),
        ] {
            validate_range_bounds(name, range, MIN_BODY_RADIUS_M, MAX_BODY_RADIUS_M)?;
        }
        for (name, range) in [
            ("rocky planet density", resolved.rocky_planet_density_kg_m3),
            ("gas giant density", resolved.gas_giant_density_kg_m3),
            ("moon density", resolved.moon_density_kg_m3),
        ] {
            validate_range_bounds(name, range, f64::MIN_POSITIVE, MAX_GENERATED_DENSITY_KG_M3)?;
        }
        for (name, range) in [
            ("binary separation", resolved.binary_separation_m),
            (
                "outer companion separation",
                resolved.outer_companion_separation_m,
            ),
        ] {
            validate_range_bounds(
                name,
                range,
                MIN_ORBIT_SEMI_MAJOR_AXIS_M,
                MAX_ORBIT_SEMI_MAJOR_AXIS_M,
            )?;
        }
        let minimum_spin_period_s = std::f64::consts::TAU / MAX_SPIN_RATE_RAD_S;
        for (name, range) in [
            ("star spin period", resolved.star_spin_period_s),
            (
                "rocky planet spin period",
                resolved.rocky_planet_spin_period_s,
            ),
            ("gas giant spin period", resolved.gas_giant_spin_period_s),
            ("moon spin period", resolved.moon_spin_period_s),
        ] {
            validate_range_bounds(name, range, minimum_spin_period_s, f64::MAX)?;
        }

        if resolved.planet_count.max > 1 {
            let log_step = (resolved.planet_orbit_radius_m.max.ln()
                - resolved.planet_orbit_radius_m.min.ln())
                / (f64::from(resolved.planet_count.max) + 1.0);
            let smallest_jittered_gap = 0.8 * log_step;
            let required_axis_ratio = MIN_PLANET_SPACING_RATIO
                * (1.0 + resolved.planet_eccentricity.max)
                / (1.0 - resolved.planet_eccentricity.max);
            if !required_axis_ratio.is_finite() || smallest_jittered_gap < required_axis_ratio.ln()
            {
                return Err(GenerationConfigError::PlanetOrbitsCannotMeetSpacing);
            }
        }

        Ok(resolved)
    }
}

#[derive(Clone, Copy)]
enum GenerationProfile {
    SolarLike,
    CompactRocky,
    GiantRich,
    MultipleStar,
}

#[derive(Clone, Copy)]
struct ProfileTendencies {
    star_count: CountRange,
    star_count_probabilities: [f64; 3],
    planet_count: CountRange,
    moon_count: CountRange,
    star_mass_kg: ValueRange,
    planet_orbit_radius_m: ValueRange,
    planet_eccentricity: ValueRange,
    planet_inclination_rad: ValueRange,
    rocky_planet_radius_m: ValueRange,
    rocky_planet_density_kg_m3: ValueRange,
    gas_giant_radius_m: ValueRange,
    gas_giant_density_kg_m3: ValueRange,
    moon_radius_m: ValueRange,
    moon_density_kg_m3: ValueRange,
    moon_eccentricity: ValueRange,
    binary_separation_m: ValueRange,
    outer_companion_separation_m: ValueRange,
    star_spin_period_s: ValueRange,
    rocky_planet_spin_period_s: ValueRange,
    gas_giant_spin_period_s: ValueRange,
    moon_spin_period_s: ValueRange,
    /// Allowed pole-tilt support; the generator applies a shared Solar-System-like bias.
    body_spin_tilt_rad: ValueRange,
    gas_giant_probability: f64,
    icy_moon_probability: f64,
    moon_tidal_lock_probability: f64,
}

fn profile_tendencies(profile: GenerationProfile) -> ProfileTendencies {
    let earth = EARTH_RADIUS_M;
    let au = ASTRONOMICAL_UNIT_M;
    match profile {
        GenerationProfile::SolarLike => ProfileTendencies {
            star_count: CountRange::new(1, 3),
            star_count_probabilities: [0.82, 0.16, 0.02],
            planet_count: CountRange::new(4, 8),
            moon_count: CountRange::new(1, 4),
            star_mass_kg: ValueRange::new(0.75 * SOLAR_MASS_KG, 1.25 * SOLAR_MASS_KG),
            planet_orbit_radius_m: ValueRange::new(0.3 * au, 30.0 * au),
            planet_eccentricity: ValueRange::new(0.01, 0.07),
            planet_inclination_rad: ValueRange::new(0.0, 2.0_f64.to_radians()),
            rocky_planet_radius_m: ValueRange::new(0.5 * earth, 2.0 * earth),
            rocky_planet_density_kg_m3: ValueRange::new(3_000.0, 8_000.0),
            gas_giant_radius_m: ValueRange::new(4.0 * earth, 12.0 * earth),
            gas_giant_density_kg_m3: ValueRange::new(500.0, 2_500.0),
            moon_radius_m: ValueRange::new(0.1 * earth, 0.45 * earth),
            moon_density_kg_m3: ValueRange::new(2_000.0, 5_500.0),
            moon_eccentricity: ValueRange::new(0.01, 0.07),
            binary_separation_m: ValueRange::new(0.02 * au, 1.0 * au),
            outer_companion_separation_m: ValueRange::new(5.0 * au, 100.0 * au),
            star_spin_period_s: ValueRange::new(10.0 * 86_400.0, 50.0 * 86_400.0),
            rocky_planet_spin_period_s: ValueRange::new(8.0 * 3_600.0, 5.0 * 86_400.0),
            gas_giant_spin_period_s: ValueRange::new(6.0 * 3_600.0, 20.0 * 3_600.0),
            moon_spin_period_s: ValueRange::new(6.0 * 3_600.0, 10.0 * 86_400.0),
            body_spin_tilt_rad: ValueRange::new(0.0, std::f64::consts::PI),
            gas_giant_probability: 0.25,
            icy_moon_probability: 0.4,
            moon_tidal_lock_probability: 0.8,
        },
        GenerationProfile::CompactRocky => ProfileTendencies {
            star_count: CountRange::new(1, 2),
            star_count_probabilities: [0.96, 0.04, 0.0],
            planet_count: CountRange::new(4, 7),
            moon_count: CountRange::new(1, 4),
            star_mass_kg: ValueRange::new(0.3 * SOLAR_MASS_KG, 0.9 * SOLAR_MASS_KG),
            planet_orbit_radius_m: ValueRange::new(0.04 * au, 8.0 * au),
            planet_eccentricity: ValueRange::new(0.01, 0.12),
            planet_inclination_rad: ValueRange::new(0.0, 5.0_f64.to_radians()),
            rocky_planet_radius_m: ValueRange::new(0.45 * earth, 1.8 * earth),
            rocky_planet_density_kg_m3: ValueRange::new(3_500.0, 8_500.0),
            gas_giant_radius_m: ValueRange::new(3.0 * earth, 9.0 * earth),
            gas_giant_density_kg_m3: ValueRange::new(600.0, 3_000.0),
            moon_radius_m: ValueRange::new(0.08 * earth, 0.35 * earth),
            moon_density_kg_m3: ValueRange::new(2_000.0, 5_500.0),
            moon_eccentricity: ValueRange::new(0.01, 0.1),
            binary_separation_m: ValueRange::new(0.01 * au, 0.5 * au),
            outer_companion_separation_m: ValueRange::new(1.0 * au, 30.0 * au),
            star_spin_period_s: ValueRange::new(5.0 * 86_400.0, 80.0 * 86_400.0),
            rocky_planet_spin_period_s: ValueRange::new(8.0 * 3_600.0, 8.0 * 86_400.0),
            gas_giant_spin_period_s: ValueRange::new(6.0 * 3_600.0, 24.0 * 3_600.0),
            moon_spin_period_s: ValueRange::new(6.0 * 3_600.0, 5.0 * 86_400.0),
            body_spin_tilt_rad: ValueRange::new(0.0, std::f64::consts::PI),
            gas_giant_probability: 0.08,
            icy_moon_probability: 0.25,
            moon_tidal_lock_probability: 0.85,
        },
        GenerationProfile::GiantRich => ProfileTendencies {
            star_count: CountRange::new(1, 3),
            star_count_probabilities: [0.78, 0.20, 0.02],
            planet_count: CountRange::new(3, 8),
            moon_count: CountRange::new(2, 5),
            star_mass_kg: ValueRange::new(0.7 * SOLAR_MASS_KG, 1.6 * SOLAR_MASS_KG),
            planet_orbit_radius_m: ValueRange::new(0.1 * au, 60.0 * au),
            planet_eccentricity: ValueRange::new(0.02, 0.16),
            planet_inclination_rad: ValueRange::new(0.0, 8.0_f64.to_radians()),
            rocky_planet_radius_m: ValueRange::new(0.5 * earth, 2.1 * earth),
            rocky_planet_density_kg_m3: ValueRange::new(3_000.0, 8_000.0),
            gas_giant_radius_m: ValueRange::new(5.0 * earth, 15.0 * earth),
            gas_giant_density_kg_m3: ValueRange::new(400.0, 2_500.0),
            moon_radius_m: ValueRange::new(0.1 * earth, 0.5 * earth),
            moon_density_kg_m3: ValueRange::new(1_800.0, 5_500.0),
            moon_eccentricity: ValueRange::new(0.01, 0.1),
            binary_separation_m: ValueRange::new(0.03 * au, 2.0 * au),
            outer_companion_separation_m: ValueRange::new(5.0 * au, 150.0 * au),
            star_spin_period_s: ValueRange::new(5.0 * 86_400.0, 40.0 * 86_400.0),
            rocky_planet_spin_period_s: ValueRange::new(8.0 * 3_600.0, 5.0 * 86_400.0),
            gas_giant_spin_period_s: ValueRange::new(6.0 * 3_600.0, 18.0 * 3_600.0),
            moon_spin_period_s: ValueRange::new(6.0 * 3_600.0, 10.0 * 86_400.0),
            body_spin_tilt_rad: ValueRange::new(0.0, std::f64::consts::PI),
            gas_giant_probability: 0.65,
            icy_moon_probability: 0.55,
            moon_tidal_lock_probability: 0.9,
        },
        GenerationProfile::MultipleStar => ProfileTendencies {
            star_count: CountRange::new(2, 3),
            star_count_probabilities: [0.0, 0.75, 0.25],
            planet_count: CountRange::new(3, 8),
            moon_count: CountRange::new(1, 4),
            star_mass_kg: ValueRange::new(0.15 * SOLAR_MASS_KG, 2.0 * SOLAR_MASS_KG),
            planet_orbit_radius_m: ValueRange::new(0.2 * au, 80.0 * au),
            planet_eccentricity: ValueRange::new(0.02, 0.2),
            planet_inclination_rad: ValueRange::new(0.0, 12.0_f64.to_radians()),
            rocky_planet_radius_m: ValueRange::new(0.4 * earth, 2.0 * earth),
            rocky_planet_density_kg_m3: ValueRange::new(2_800.0, 8_500.0),
            gas_giant_radius_m: ValueRange::new(4.0 * earth, 14.0 * earth),
            gas_giant_density_kg_m3: ValueRange::new(400.0, 2_800.0),
            moon_radius_m: ValueRange::new(0.08 * earth, 0.5 * earth),
            moon_density_kg_m3: ValueRange::new(1_800.0, 5_500.0),
            moon_eccentricity: ValueRange::new(0.01, 0.12),
            binary_separation_m: ValueRange::new(0.01 * au, 5.0 * au),
            outer_companion_separation_m: ValueRange::new(1.0 * au, 250.0 * au),
            star_spin_period_s: ValueRange::new(2.0 * 86_400.0, 120.0 * 86_400.0),
            rocky_planet_spin_period_s: ValueRange::new(6.0 * 3_600.0, 10.0 * 86_400.0),
            gas_giant_spin_period_s: ValueRange::new(5.0 * 3_600.0, 24.0 * 3_600.0),
            moon_spin_period_s: ValueRange::new(6.0 * 3_600.0, 20.0 * 86_400.0),
            body_spin_tilt_rad: ValueRange::new(0.0, std::f64::consts::PI),
            gas_giant_probability: 0.35,
            icy_moon_probability: 0.45,
            moon_tidal_lock_probability: 0.75,
        },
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

fn validate_range_bounds(
    name: &'static str,
    range: ValueRange,
    minimum: f64,
    maximum: f64,
) -> Result<(), GenerationConfigError> {
    if range.min < minimum || range.max > maximum {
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

fn validate_gas_giant_appearance(
    settings: GasGiantAppearanceSettings,
) -> Result<(), GenerationConfigError> {
    if !settings.whimsy.is_finite() || !(0.0..=1.0).contains(&settings.whimsy) {
        return Err(GenerationConfigError::InvalidAppearanceSetting { name: "whimsy" });
    }
    if let Some(probability) = settings.marbled_style_probability {
        validate_probability("marbled_style_probability", probability)?;
    }

    for (name, color) in [
        ("base color", settings.base_color_srgb),
        ("band color", settings.band_color_srgb),
        ("storm color", settings.storm_color_srgb),
    ] {
        if color.is_some_and(|color| {
            color
                .iter()
                .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
        }) {
            return Err(GenerationConfigError::InvalidAppearanceSetting { name });
        }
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
    /// Canonicalized input settings, including normalized profile weights.
    pub config: GenerationConfig,
    /// Effective distribution ranges and probabilities used by the generator.
    pub resolved_config: ResolvedGenerationConfig,
    pub frames: Vec<OrbitalFrameRecord>,
    /// Canonical order is star, then each planet and its moons in slot order.
    pub bodies: Vec<BodyRecord>,
}
