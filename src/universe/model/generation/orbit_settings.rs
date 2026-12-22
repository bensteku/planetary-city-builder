use super::super::constants::ASTRONOMICAL_UNIT_M;
use super::config::ValueRange;
use serde::{Deserialize, Serialize};

/// Editable priors for the relative Kepler orbits that make binary and triple systems.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StellarOrbitGenerationSettings {
    /// Eccentricity support for the close pair in a binary or hierarchical triple.
    pub binary_eccentricity: ValueRange,
    /// Eccentricity support for the outer orbit in a hierarchical triple.
    pub outer_companion_eccentricity: ValueRange,
    /// Inclination support for stellar relative orbits, in radians from the system plane.
    pub inclination_rad: ValueRange,
    /// Upper eccentricity tendency at and below the circularization period.
    pub short_period_eccentricity_max: f64,
    /// Period, in days, below which the close-orbit eccentricity cap is used.
    pub circularization_period_days: f64,
    /// Period, in days, above which the configured eccentricity support is fully available.
    pub full_eccentricity_period_days: f64,
    /// Exponent for p(e) proportional to e^exponent after the period-dependent cap.
    pub eccentricity_power: f64,
    /// Standard deviation in dex for the bounded log-normal semimajor-axis draw.
    pub semi_major_axis_log10_std_dev_dex: f64,
    /// Safety multiplier on the Mardling-Aarseth hierarchical stability threshold.
    pub hierarchy_safety_factor: f64,
}

impl Default for StellarOrbitGenerationSettings {
    fn default() -> Self {
        Self {
            binary_eccentricity: ValueRange::new(0.0, 0.7),
            outer_companion_eccentricity: ValueRange::new(0.0, 0.7),
            inclination_rad: ValueRange::new(0.0, 20.0_f64.to_radians()),
            short_period_eccentricity_max: 0.05,
            circularization_period_days: 10.0,
            full_eccentricity_period_days: 1_000.0,
            eccentricity_power: 0.5,
            semi_major_axis_log10_std_dev_dex: 1.5,
            hierarchy_safety_factor: 1.2,
        }
    }
}

/// Editable architecture and stability controls for planets in multi-star systems.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlanetaryOrbitGenerationSettings {
    /// Chance that a multiple-star system's generated planet family orbits one star.
    /// A failed draw keeps the existing circumbarycentric family when a stable zone exists.
    pub circumstellar_probability: f64,
    /// Support for semimajor axes of planets orbiting an individual star, in meters.
    pub circumstellar_semi_major_axis_m: ValueRange,
    /// Margin applied outside empirical binary stability boundaries.
    pub stability_margin: f64,
    /// Allowed tilt of generated planet planes from their stellar or barycentric parent plane.
    pub orbital_plane_tilt_rad: ValueRange,
}

impl Default for PlanetaryOrbitGenerationSettings {
    fn default() -> Self {
        let au = ASTRONOMICAL_UNIT_M;
        Self {
            circumstellar_probability: 0.35,
            circumstellar_semi_major_axis_m: ValueRange::new(0.02 * au, 10.0 * au),
            stability_margin: 0.15,
            orbital_plane_tilt_rad: ValueRange::new(0.0, 5.0_f64.to_radians()),
        }
    }
}
