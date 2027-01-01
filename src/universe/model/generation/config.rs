use std::fmt;

use serde::{Deserialize, Serialize};

use super::super::constants::{MAX_MINOR_MOONS_PER_PLANET, SOLAR_MASS_KG};
use super::super::habitability::{HabitabilityScreenSettings, HabitabilityScreenSettingsError};
use super::major_moons::MajorMoonGenerationSettings;
use super::orbit_settings::{PlanetaryOrbitGenerationSettings, StellarOrbitGenerationSettings};
use super::star_like_settings::{AccretionDiskGenerationSettings, StarLikeObjectWeights};
use super::stellar_population_weights::StellarPopulationSettings;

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

/// Independent, bounded population and orbit controls for minor moons.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MinorMoonGenerationSettings {
    /// Inclusive bounded support for the host-conditioned Poisson population law.
    pub count_per_planet: CountRange,
    /// Expected count around rocky hosts before the mild host-mass scaling.
    pub rocky_host_count_rate: f64,
    /// Expected count around unringed gas giants before host-mass scaling.
    pub gas_giant_count_rate: f64,
    /// Expected count around ringed gas giants before host-mass scaling.
    pub ringed_gas_giant_count_rate: f64,
    /// Count scales as (host mass / Earth or Jupiter mass)^exponent.
    pub host_mass_count_exponent: f64,
    pub radius_m: ValueRange,
    /// Differential size law dN/dR ∝ R^-exponent over radius_m.
    pub size_distribution_exponent: f64,
    pub density_kg_m3: ValueRange,
    /// Eccentricity range for the common, dynamically cool population.
    pub cold_eccentricity: ValueRange,
    /// Probability that a minor moon uses the separate high-eccentricity range.
    pub high_eccentricity_probability: f64,
    pub high_eccentricity: ValueRange,
    /// Rayleigh spread of orbital-plane tilt around the host's equator, in radians.
    pub orbital_plane_tilt_std_dev_rad: f64,
    /// Rayleigh spread for an optional third ring-plane moonlet; baseline embedded bodies are coplanar.
    pub ring_plane_tilt_std_dev_rad: f64,
    /// Per-host chance to add a third ring-plane moonlet beyond the two baseline embedded bodies.
    pub ring_plane_orbit_probability: f64,
    /// Per-regular-moon chance of a generated synchronous spin state.
    pub regular_tidal_lock_probability: f64,
    /// Per-ring-plane moonlet chance of a generated synchronous spin state.
    pub ring_plane_tidal_lock_probability: f64,
    pub spin_period_s: ValueRange,
}

impl Default for MinorMoonGenerationSettings {
    fn default() -> Self {
        Self {
            count_per_planet: CountRange::new(0, MAX_MINOR_MOONS_PER_PLANET),
            rocky_host_count_rate: 0.7,
            gas_giant_count_rate: 100.0,
            ringed_gas_giant_count_rate: 140.0,
            host_mass_count_exponent: 0.12,
            radius_m: ValueRange::new(3_000.0, 30_000.0),
            size_distribution_exponent: 2.8,
            density_kg_m3: ValueRange::new(300.0, 10_000.0),
            cold_eccentricity: ValueRange::new(0.0, 0.04),
            high_eccentricity_probability: 0.15,
            high_eccentricity: ValueRange::new(0.10, 0.55),
            orbital_plane_tilt_std_dev_rad: 2.5_f64.to_radians(),
            ring_plane_tilt_std_dev_rad: 0.35_f64.to_radians(),
            ring_plane_orbit_probability: 0.70,
            regular_tidal_lock_probability: 0.45,
            ring_plane_tidal_lock_probability: 0.95,
            spin_period_s: ValueRange::new(7_200.0, 86_400.0),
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

impl GenerationConfig {
    /// Reproducible solar-type generation settings for showcases and controlled fixtures.
    pub fn solar_like() -> Self {
        Self {
            stellar_population: StellarPopulationSettings::solar_like(),
            star_like_object_weights: StarLikeObjectWeights {
                star: 1.0,
                brown_dwarf: 0.0,
                white_dwarf: 0.0,
                neutron_star: 0.0,
                black_hole: 0.0,
            },
            overrides: GenerationOverrides {
                star_count: Some(CountRange::new(1, 1)),
                star_mass_kg: Some(ValueRange::new(SOLAR_MASS_KG, SOLAR_MASS_KG)),
                ..GenerationOverrides::default()
            },
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerationOverrides {
    pub star_count: Option<CountRange>,
    pub planet_count: Option<CountRange>,
    pub major_moons: Option<MajorMoonGenerationSettings>,
    /// Hard stellar mass support in kg, intersected with each selected class's support.
    pub star_mass_kg: Option<ValueRange>,
    /// Allowed class-relative radius scale factors; luminosity remains derived from temperature and radius.
    pub star_radius_multiplier: Option<ValueRange>,
    /// Allowed class-relative luminosity scale factors; must be compatible with the radius support.
    pub star_luminosity_multiplier: Option<ValueRange>,
    pub planet_orbit_radius_m: Option<ValueRange>,
    pub planet_eccentricity: Option<ValueRange>,
    pub planet_inclination_rad: Option<ValueRange>,
    pub rocky_planet_radius_m: Option<ValueRange>,
    pub rocky_planet_density_kg_m3: Option<ValueRange>,
    pub gas_giant_radius_m: Option<ValueRange>,
    pub gas_giant_density_kg_m3: Option<ValueRange>,
    pub moon_eccentricity: Option<ValueRange>,
    pub binary_separation_m: Option<ValueRange>,
    pub outer_companion_separation_m: Option<ValueRange>,
    /// Full manually-authored stellar orbital-shape and hierarchy settings.
    pub stellar_orbits: Option<StellarOrbitGenerationSettings>,
    /// Full manually-authored multi-star planet architecture and stability settings.
    pub planetary_orbits: Option<PlanetaryOrbitGenerationSettings>,
    pub star_spin_period_s: Option<ValueRange>,
    pub rocky_planet_spin_period_s: Option<ValueRange>,
    pub gas_giant_spin_period_s: Option<ValueRange>,
    pub moon_spin_period_s: Option<ValueRange>,
    /// Allowed pole-tilt support. Sampling favors small tilts and rare outliers.
    pub body_spin_tilt_rad: Option<ValueRange>,
    pub gas_giant_probability: Option<f64>,
    /// Per-moon chance of generating a synchronous spin state.
    pub moon_tidal_lock_probability: Option<f64>,
    /// System-wide occurrence probability applied independently to each gas giant.
    pub ring_system_probability: Option<f64>,
    /// Scenario control: force a ring on the gas giant with the smallest semimajor axis.
    pub force_innermost_gas_giant_ring: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GenerationConfig {
    /// Deterministic one-center fixtures for kind-specific visual development.
    pub star_like_object_fixture: Option<StarLikeObjectFixture>,
    /// Editorial kind weights applied to generated single-center systems.
    pub star_like_object_weights: StarLikeObjectWeights,
    pub accretion_disks: AccretionDiskGenerationSettings,
    pub profile_weights: GenerationProfileWeights,
    pub stellar_population: StellarPopulationSettings,
    pub overrides: GenerationOverrides,
    pub gas_giant_appearance: GasGiantAppearanceSettings,
    pub minor_moons: MinorMoonGenerationSettings,
    pub habitability_screen: HabitabilityScreenSettings,
    /// Controls whether eligible names may be drawn more than once in one system.
    pub name_draw_policy: NameDrawPolicy,
}

/// Policy for drawing names from the eligible list entries for one generated system.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NameDrawPolicy {
    /// Every body draws independently and may reuse a name.
    AllowRedraws,
    /// A displayed name is drawn at most once; exhausted targets retain their ID name.
    #[default]
    Unique,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StarLikeObjectFixture {
    BrownDwarf,
    WhiteDwarf,
    NeutronStar,
    AccretingNeutronStar,
    IsolatedBlackHole,
    AccretingBlackHole,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ResolvedGenerationConfig {
    /// Selected development fixture, if this system uses one.
    #[serde(default)]
    pub star_like_object_fixture: Option<StarLikeObjectFixture>,
    /// Normalized kind weights applied to generated single-center systems.
    #[serde(default)]
    pub star_like_object_weights: StarLikeObjectWeights,
    #[serde(default)]
    pub accretion_disks: AccretionDiskGenerationSettings,
    /// Normalized profile weights used to blend the distributions below.
    pub profile_weights: GenerationProfileWeights,
    /// Normalized stellar population weights, independent of system-architecture profiles.
    #[serde(default)]
    pub stellar_population: StellarPopulationSettings,
    /// Deterministic render-generation controls, kept separate from physical RNG streams.
    pub gas_giant_appearance: GasGiantAppearanceSettings,
    /// Defaults the minor-body population block when reading older snapshots.
    #[serde(default)]
    pub minor_moons: MinorMoonGenerationSettings,
    /// Defaults the habitability screen settings when reading older snapshots.
    #[serde(default)]
    pub habitability_screen: HabitabilityScreenSettings,
    pub major_moons: MajorMoonGenerationSettings,
    pub star_count: CountRange,
    pub planet_count: CountRange,
    #[serde(default)]
    /// Optional hard mass constraint used within the selected class population.
    pub star_mass_kg: Option<ValueRange>,
    /// Optional class-relative scale constraints retained in generated provenance.
    #[serde(default)]
    pub star_radius_multiplier: Option<ValueRange>,
    #[serde(default)]
    pub star_luminosity_multiplier: Option<ValueRange>,
    pub planet_orbit_radius_m: ValueRange,
    pub planet_eccentricity: ValueRange,
    pub planet_inclination_rad: ValueRange,
    pub rocky_planet_radius_m: ValueRange,
    pub rocky_planet_density_kg_m3: ValueRange,
    pub gas_giant_radius_m: ValueRange,
    pub gas_giant_density_kg_m3: ValueRange,
    pub moon_eccentricity: ValueRange,
    pub binary_separation_m: ValueRange,
    pub outer_companion_separation_m: ValueRange,
    #[serde(default)]
    pub stellar_orbits: StellarOrbitGenerationSettings,
    #[serde(default)]
    pub planetary_orbits: PlanetaryOrbitGenerationSettings,
    pub star_spin_period_s: ValueRange,
    pub rocky_planet_spin_period_s: ValueRange,
    pub gas_giant_spin_period_s: ValueRange,
    /// Spin-period range used for generated moons that are not synchronous.
    pub moon_spin_period_s: ValueRange,
    pub body_spin_tilt_rad: ValueRange,
    pub gas_giant_probability: f64,
    /// Per-moon chance of generating a synchronous spin state.
    pub moon_tidal_lock_probability: f64,
    /// Global ring occurrence chance applied independently to each gas giant.
    pub ring_system_probability: f64,
    /// Force a generated profile on the innermost gas giant when requested.
    pub force_innermost_gas_giant_ring: bool,
    pub star_count_probabilities: [f64; 3],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GenerationConfigError {
    InvalidProfileWeights,
    InvalidStellarPopulationWeights,
    InvalidStarLikeObjectWeights,
    IncompatibleStarLikeObjectOverrides,
    InvalidAccretionDiskSetting {
        name: &'static str,
    },
    IncompatibleStellarOverrides,
    InvalidStarLikeObjectFixture,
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
    InvalidMinorMoonPlaneTilt {
        name: &'static str,
    },
    InvalidMinorMoonPopulationParameter {
        name: &'static str,
    },
    InvalidMajorMoonSetting {
        name: &'static str,
    },
    InvalidStellarOrbitSetting {
        name: &'static str,
    },
    InvalidPlanetaryOrbitSetting {
        name: &'static str,
    },
    InvalidHabitabilityScreenSettings(HabitabilityScreenSettingsError),
    MinorMoonHotEccentricityOverlapsColdRange,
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
            Self::InvalidStellarPopulationWeights => write!(
                formatter,
                "stellar population weights must be finite, nonnegative, and have a positive sum"
            ),
            Self::InvalidStarLikeObjectWeights => write!(
                formatter,
                "star-like object weights must be finite, nonnegative, and have a positive sum"
            ),
            Self::IncompatibleStarLikeObjectOverrides => write!(
                formatter,
                "ordinary-star physical or spin overrides require ordinary-star-only single-center weights"
            ),
            Self::InvalidAccretionDiskSetting { name } => {
                write!(formatter, "invalid accretion-disk setting: {name}")
            }
            Self::IncompatibleStellarOverrides => write!(
                formatter,
                "stellar overrides have no compatible physical support for a positively weighted stellar class"
            ),
            Self::InvalidStarLikeObjectFixture => write!(
                formatter,
                "star-like object fixtures require exactly one central object and cannot use ordinary-star physical overrides"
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
            Self::InvalidMinorMoonPlaneTilt { name } => write!(
                formatter,
                "minor-moon {name} must be finite and within its supported radian range"
            ),
            Self::InvalidMinorMoonPopulationParameter { name } => write!(
                formatter,
                "minor-moon generation parameter {name} is outside its supported range"
            ),
            Self::InvalidMajorMoonSetting { name } => write!(
                formatter,
                "major-moon generation setting {name} is outside its supported range"
            ),
            Self::InvalidStellarOrbitSetting { name } => write!(
                formatter,
                "stellar-orbit generation setting {name} is outside its supported range"
            ),
            Self::InvalidPlanetaryOrbitSetting { name } => write!(
                formatter,
                "planetary-orbit generation setting {name} is outside its supported range"
            ),
            Self::InvalidHabitabilityScreenSettings(error) => error.fmt(formatter),
            Self::MinorMoonHotEccentricityOverlapsColdRange => write!(
                formatter,
                "minor-moon high-eccentricity range must start above the cold range"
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
