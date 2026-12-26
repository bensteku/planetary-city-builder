use std::fmt;

use serde::{Deserialize, Serialize};

use super::{BodyId, OrbitElements, OrbitalFrameId, ValueRange};

pub const HABITABILITY_SCREEN_ALGORITHM_VERSION: u32 = 5;

/// Fractional physical padding around the maximum circumstellar orbital envelope.
pub const CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION: f64 = 0.025;
/// Uniform mean-anomaly samples per independent stellar frame orbit used by the sweep mask.
pub const CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT: u16 = 64;

pub const MIN_HABITABILITY_CELLS_PER_SIDE: u16 = 8;
pub const MAX_HABITABILITY_CELLS_PER_SIDE: u16 = 256;
pub const MIN_STELLAR_PHASE_SAMPLES: u16 = 4;
pub const MAX_STELLAR_PHASE_SAMPLES: u16 = 64;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HabitabilityScreenSettings {
    /// Number of square-grid cells along each side of one orbital-family map; dimensionless.
    pub cells_per_side: u16,
    /// Number of deterministic stellar phase configurations averaged per grid cell; dimensionless.
    pub stellar_phase_samples: u16,
    /// Inclusive lower mean bolometric flux bound in Earth-equivalent units.
    pub min_mean_flux_earth: f64,
    /// Inclusive upper mean bolometric flux bound in Earth-equivalent units.
    pub max_mean_flux_earth: f64,
}

impl Default for HabitabilityScreenSettings {
    fn default() -> Self {
        Self {
            cells_per_side: 128,
            stellar_phase_samples: 64,
            min_mean_flux_earth: 0.25,
            max_mean_flux_earth: 1.5,
        }
    }
}

impl HabitabilityScreenSettings {
    pub fn validate(self) -> Result<(), HabitabilityScreenSettingsError> {
        if !(MIN_HABITABILITY_CELLS_PER_SIDE..=MAX_HABITABILITY_CELLS_PER_SIDE)
            .contains(&self.cells_per_side)
        {
            return Err(HabitabilityScreenSettingsError::CellsPerSideOutOfRange);
        }
        if !(MIN_STELLAR_PHASE_SAMPLES..=MAX_STELLAR_PHASE_SAMPLES)
            .contains(&self.stellar_phase_samples)
        {
            return Err(HabitabilityScreenSettingsError::StellarPhaseSamplesOutOfRange);
        }
        if !self.min_mean_flux_earth.is_finite()
            || !self.max_mean_flux_earth.is_finite()
            || self.min_mean_flux_earth < 0.0
            || self.min_mean_flux_earth > self.max_mean_flux_earth
        {
            return Err(HabitabilityScreenSettingsError::InvalidMeanFluxRange);
        }
        Ok(())
    }

    pub const fn mean_flux_range_earth(self) -> ValueRange {
        ValueRange::new(self.min_mean_flux_earth, self.max_mean_flux_earth)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HabitabilityScreenSettingsError {
    CellsPerSideOutOfRange,
    StellarPhaseSamplesOutOfRange,
    InvalidMeanFluxRange,
}

impl fmt::Display for HabitabilityScreenSettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CellsPerSideOutOfRange => write!(
                formatter,
                "cells_per_side must be in {MIN_HABITABILITY_CELLS_PER_SIDE}..={MAX_HABITABILITY_CELLS_PER_SIDE}"
            ),
            Self::StellarPhaseSamplesOutOfRange => write!(
                formatter,
                "stellar_phase_samples must be in {MIN_STELLAR_PHASE_SAMPLES}..={MAX_STELLAR_PHASE_SAMPLES}"
            ),
            Self::InvalidMeanFluxRange => write!(
                formatter,
                "mean flux bounds must be finite, nonnegative, and ordered in Earth-equivalent units"
            ),
        }
    }
}

impl std::error::Error for HabitabilityScreenSettingsError {}

/// Stable domain identity for a circumstellar or circumbarycentric candidate-orbit family.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum OrbitalFamilyId {
    Circumstellar { host: BodyId },
    Circumbarycentric { frame: OrbitalFrameId },
}

impl OrbitalFamilyId {
    pub const fn kind(self) -> OrbitalFamilyKind {
        match self {
            Self::Circumstellar { .. } => OrbitalFamilyKind::Circumstellar,
            Self::Circumbarycentric { .. } => OrbitalFamilyKind::Circumbarycentric,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrbitalFamilyKind {
    Circumstellar,
    Circumbarycentric,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HabitabilityScreen {
    pub algorithm_version: u32,
    pub settings: HabitabilityScreenSettings,
    pub families: Vec<OrbitalFamilyScreen>,
    pub planet_assessments: Vec<PlanetHabitabilityAssessment>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitalFamilyScreen {
    pub id: OrbitalFamilyId,
    /// Reference orbit defining the local map plane; `None` uses the system reference plane.
    pub plane_reference: Option<OrbitElements>,
    /// Inclusive stable semimajor-axis interval, in metres.
    pub stable_semi_major_axis_range_m: ValueRange,
    /// Half-width of the square map in physical metres.
    pub grid_half_extent_m: f64,
    /// Cell records in row-major order; side length comes from `HabitabilityScreen::settings`.
    pub cells: Vec<HabitabilityCell>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HabitabilityCell {
    /// Stellar-phase mean bolometric flux averaged around the circular reference orbit at this
    /// radius, in Earth-equivalent units; `None` when any sampled orbit intersects a star or
    /// when a circumstellar sweep suppresses this barycentric cell.
    pub mean_flux_earth: Option<f64>,
    /// Whether this cell's circular reference radius lies in the family's stable interval.
    pub stable_circular_reference_radius: bool,
    /// Whether the finite mean flux lies within the screen's configured inclusive bounds.
    pub within_flux_range: bool,
    /// Whether this barycentric cell lies in the conservatively sampled sweep of a viable
    /// circumstellar family and is therefore omitted from barycentric flux classification.
    #[serde(default)]
    pub suppressed_by_circumstellar_sweep: bool,
}

impl HabitabilityCell {
    pub fn is_potentially_habitable(self) -> bool {
        self.stable_circular_reference_radius
            && self.within_flux_range
            && !self.suppressed_by_circumstellar_sweep
            && self.mean_flux_earth.is_some_and(f64::is_finite)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetHabitabilityAssessment {
    pub planet_id: BodyId,
    pub family_id: OrbitalFamilyId,
    /// Whether the full planetary orbit satisfies the selected family's stability rule.
    pub stable_family_orbit: bool,
    /// Fraction in `[0, 1]` of sampled orbital positions whose local circular-reference orbit
    /// mean flux is within the configured interval. This is a screening proxy for eccentric
    /// planets. `None` means the orbit is unstable and was not sampled.
    pub orbit_flux_coverage: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::super::generation::GenerationConfig;
    use super::*;
    use crate::universe::SystemId;

    #[test]
    fn default_settings_are_valid_and_use_earth_equivalent_flux() {
        let settings = HabitabilityScreenSettings::default();
        assert!(settings.validate().is_ok());
        assert_eq!(settings.cells_per_side, 128);
        assert_eq!(settings.stellar_phase_samples, 64);
        assert_eq!(settings.mean_flux_range_earth(), ValueRange::new(0.25, 1.5));
    }

    #[test]
    fn settings_reject_unbounded_resolution_and_invalid_flux_ranges() {
        let maximum_settings = HabitabilityScreenSettings {
            cells_per_side: MAX_HABITABILITY_CELLS_PER_SIDE,
            stellar_phase_samples: MAX_STELLAR_PHASE_SAMPLES,
            ..HabitabilityScreenSettings::default()
        };
        assert!(maximum_settings.validate().is_ok());

        let settings = HabitabilityScreenSettings {
            cells_per_side: 0,
            ..HabitabilityScreenSettings::default()
        };
        assert_eq!(
            settings.validate(),
            Err(HabitabilityScreenSettingsError::CellsPerSideOutOfRange)
        );

        let settings = HabitabilityScreenSettings {
            stellar_phase_samples: MAX_STELLAR_PHASE_SAMPLES + 1,
            ..HabitabilityScreenSettings::default()
        };
        assert_eq!(
            settings.validate(),
            Err(HabitabilityScreenSettingsError::StellarPhaseSamplesOutOfRange)
        );

        let settings = HabitabilityScreenSettings {
            min_mean_flux_earth: 1.5,
            max_mean_flux_earth: 0.25,
            ..HabitabilityScreenSettings::default()
        };
        assert_eq!(
            settings.validate(),
            Err(HabitabilityScreenSettingsError::InvalidMeanFluxRange)
        );

        let settings = HabitabilityScreenSettings {
            max_mean_flux_earth: f64::INFINITY,
            ..HabitabilityScreenSettings::default()
        };
        assert_eq!(
            settings.validate(),
            Err(HabitabilityScreenSettingsError::InvalidMeanFluxRange)
        );

        let config = GenerationConfig {
            habitability_screen: settings,
            ..GenerationConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(
                super::super::generation::GenerationConfigError::InvalidHabitabilityScreenSettings(
                    HabitabilityScreenSettingsError::InvalidMeanFluxRange
                )
            )
        ));
    }

    #[test]
    fn family_id_serialization_keeps_stable_domain_identity() {
        let family_id = OrbitalFamilyId::Circumstellar {
            host: BodyId::star(SystemId(7)),
        };
        let serialized = serde_json::to_string(&family_id).unwrap();
        let restored: OrbitalFamilyId = serde_json::from_str(&serialized).unwrap();
        assert_eq!(restored, family_id);
        assert_eq!(restored.kind(), OrbitalFamilyKind::Circumstellar);
    }

    #[test]
    fn invalid_flux_samples_cannot_classify_as_potential_cells() {
        let invalid_cell = HabitabilityCell {
            mean_flux_earth: None,
            stable_circular_reference_radius: true,
            within_flux_range: true,
            suppressed_by_circumstellar_sweep: false,
        };
        assert!(!invalid_cell.is_potentially_habitable());

        let valid_cell = HabitabilityCell {
            mean_flux_earth: Some(1.0),
            ..invalid_cell
        };
        assert!(valid_cell.is_potentially_habitable());
    }

    #[test]
    fn generation_resolution_preserves_effective_screen_settings() {
        let settings = HabitabilityScreenSettings {
            cells_per_side: 48,
            stellar_phase_samples: 24,
            min_mean_flux_earth: 0.4,
            max_mean_flux_earth: 1.8,
        };
        let config = GenerationConfig {
            habitability_screen: settings,
            ..GenerationConfig::default()
        };

        assert_eq!(config.resolve().unwrap().habitability_screen, settings);
    }

    #[test]
    fn older_generation_settings_deserialize_with_screen_defaults() {
        let expected = HabitabilityScreenSettings::default();
        let mut config = serde_json::to_value(GenerationConfig::default()).unwrap();
        config
            .as_object_mut()
            .unwrap()
            .remove("habitability_screen");
        let restored: GenerationConfig = serde_json::from_value(config).unwrap();
        assert_eq!(restored.habitability_screen, expected);

        let mut resolved =
            serde_json::to_value(GenerationConfig::default().resolve().unwrap()).unwrap();
        resolved
            .as_object_mut()
            .unwrap()
            .remove("habitability_screen");
        let restored: super::super::generation::ResolvedGenerationConfig =
            serde_json::from_value(resolved).unwrap();
        assert_eq!(restored.habitability_screen, expected);
    }
}
