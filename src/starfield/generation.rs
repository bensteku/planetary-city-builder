mod population_fit;
mod sampling;

use super::{
    SphericalStarfieldBounds, StarfieldBoundsError, StarfieldOriginPlacement, StarfieldPositionM,
};
use super::{StarfieldFixture, generate_starfield_fixtures};
use serde::{Deserialize, Serialize};
use std::fmt;

pub const STARFIELD_GENERATOR_VERSION: u32 = 3;
pub const STARFIELD_POPULATION_FIT_VERSION: u32 = population_fit::STARFIELD_POPULATION_FIT_VERSION;
/// Hard ceiling for generated records; visual candidate culling has a separate later budget.
pub const MAX_STARFIELD_SOURCE_COUNT: u32 = 1_000_000;

pub(super) fn fitted_angular_density_ratio(longitude_deg: f64, latitude_deg: f64) -> f64 {
    population_fit::angular_density_ratio(longitude_deg, latitude_deg)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldDistanceRangeM {
    pub min_m: f64,
    pub max_m: f64,
}

impl StarfieldDistanceRangeM {
    pub const fn new(min_m: f64, max_m: f64) -> Self {
        Self { min_m, max_m }
    }

    fn is_valid(self, allow_zero_minimum: bool) -> bool {
        let minimum_is_valid = if allow_zero_minimum {
            self.min_m >= 0.0
        } else {
            self.min_m > 0.0
        };
        self.min_m.is_finite()
            && self.max_m.is_finite()
            && minimum_is_valid
            && self.max_m >= self.min_m
    }

    pub fn contains(self, distance_m: f64) -> bool {
        if !distance_m.is_finite() {
            return false;
        }
        let tolerance_m = self.max_m.abs().max(self.min_m.abs()).max(1.0) * (16.0 * f64::EPSILON);
        distance_m >= self.min_m - tolerance_m && distance_m <= self.max_m + tolerance_m
    }
}

/// Required global-generation inputs. The population fit is immutable and versioned; only its
/// radial envelope and the world-specific placement/population size are generation inputs.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldGenerationSettings {
    pub bounds: SphericalStarfieldBounds,
    pub source_count: u32,
    pub population_fit_version: u32,
    /// Distance from Sol to the playable-region center, sampled in physical meters. The
    /// provisional startup profile keeps this close to the sum of the settled and playable radii.
    pub origin_distance_from_sol_m: StarfieldDistanceRangeM,
    /// Physical radial envelope of the fitted background population, in meters. The observed
    /// log-distance bin shape is mapped across this interval so its extent remains configurable.
    pub background_distance_from_origin_m: StarfieldDistanceRangeM,
}

impl StarfieldGenerationSettings {
    pub fn validate(self) -> Result<(), StarfieldSettingsError> {
        self.bounds
            .validate()
            .map_err(StarfieldSettingsError::InvalidBounds)?;
        if self.source_count > MAX_STARFIELD_SOURCE_COUNT {
            return Err(StarfieldSettingsError::SourceCountExceedsLimit {
                count: self.source_count,
                limit: MAX_STARFIELD_SOURCE_COUNT,
            });
        }
        if self.population_fit_version != STARFIELD_POPULATION_FIT_VERSION {
            return Err(StarfieldSettingsError::UnsupportedPopulationFitVersion(
                self.population_fit_version,
            ));
        }
        if !self.origin_distance_from_sol_m.is_valid(true) {
            return Err(StarfieldSettingsError::InvalidOriginDistanceRange);
        }
        if !self.background_distance_from_origin_m.is_valid(false) {
            return Err(StarfieldSettingsError::InvalidBackgroundDistanceRange);
        }
        let minimum_background_radius_m = self
            .bounds
            .minimum_background_radius_m()
            .map_err(StarfieldSettingsError::InvalidBounds)?;
        if self.background_distance_from_origin_m.min_m < minimum_background_radius_m {
            return Err(StarfieldSettingsError::BackgroundDistanceInsidePlayableBoundary);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct StarfieldSourceId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SyntheticBackgroundStar {
    pub id: StarfieldSourceId,
    pub position_m: StarfieldPositionM,
    /// Gaia DR3 apparent G-band magnitude. This is observed brightness, not intrinsic luminosity.
    pub apparent_magnitude_g: f64,
    /// Gaia BP minus RP observed color index; it is not a stellar effective temperature.
    pub bp_rp_color_index: f64,
}

/// Deterministic global starfield data and the provenance needed to inspect or reproduce it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedStarfield {
    pub seed: u64,
    pub generator_version: u32,
    pub settings: StarfieldGenerationSettings,
    pub origin_placement: StarfieldOriginPlacement,
    /// Stable source-ID order; generated systems do not participate in this record list.
    pub synthetic_stars: Vec<SyntheticBackgroundStar>,
    /// Fixed astronomical fixtures, transformed into this save's starfield-origin frame.
    pub fixtures: Vec<StarfieldFixture>,
}

impl GeneratedStarfield {
    pub fn validate(&self) -> Result<(), StarfieldSettingsError> {
        if self.generator_version != STARFIELD_GENERATOR_VERSION {
            return Err(StarfieldSettingsError::UnsupportedGeneratorVersion(
                self.generator_version,
            ));
        }
        self.settings.validate()?;
        self.origin_placement
            .validate()
            .map_err(|_| StarfieldSettingsError::InvalidOriginPlacement)?;
        let origin_distance_m = self
            .origin_placement
            .sol_to_origin_m
            .length_m()
            .ok_or(StarfieldSettingsError::InvalidOriginPlacement)?;
        if !self
            .settings
            .origin_distance_from_sol_m
            .contains(origin_distance_m)
        {
            return Err(StarfieldSettingsError::InvalidOriginPlacement);
        }
        if self.synthetic_stars.len() != self.settings.source_count as usize {
            return Err(StarfieldSettingsError::GeneratedSourceCountMismatch);
        }

        for (index, star) in self.synthetic_stars.iter().enumerate() {
            let expected_id = StarfieldSourceId(index as u32);
            let distance_m = star
                .position_m
                .distance_from_origin_m()
                .ok_or(StarfieldSettingsError::InvalidGeneratedSource(star.id))?;
            if star.id != expected_id
                || !self
                    .settings
                    .background_distance_from_origin_m
                    .contains(distance_m)
                || !self
                    .settings
                    .bounds
                    .accepts_background_position(star.position_m)
                || !population_fit::contains_apparent_magnitude(star.apparent_magnitude_g)
                || !population_fit::contains_bp_rp_color(star.bp_rp_color_index)
            {
                return Err(StarfieldSettingsError::InvalidGeneratedSource(star.id));
            }
        }
        if self.fixtures != generate_starfield_fixtures(self.origin_placement) {
            return Err(StarfieldSettingsError::GeneratedFixtureRecordsMismatch);
        }
        Ok(())
    }
}

pub fn generate_starfield(
    seed: u64,
    settings: StarfieldGenerationSettings,
) -> Result<GeneratedStarfield, StarfieldSettingsError> {
    settings.validate()?;
    let generated = sampling::generate(seed, settings);
    generated.validate()?;
    Ok(generated)
}

/// Generate starfield sources at a caller-owned origin placement.
///
/// The seed controls background-source data; the provided placement belongs to the separate
/// world-placement stream and must already be expressed in the fixed galactic frame.
pub fn generate_starfield_at_origin(
    seed: u64,
    settings: StarfieldGenerationSettings,
    origin_placement: StarfieldOriginPlacement,
) -> Result<GeneratedStarfield, StarfieldSettingsError> {
    settings.validate()?;
    let generated = sampling::generate_at_origin(seed, settings, origin_placement);
    generated.validate()?;
    Ok(generated)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StarfieldSettingsError {
    InvalidBounds(StarfieldBoundsError),
    SourceCountExceedsLimit { count: u32, limit: u32 },
    InvalidOriginDistanceRange,
    InvalidBackgroundDistanceRange,
    BackgroundDistanceInsidePlayableBoundary,
    InvalidOriginPlacement,
    GeneratedSourceCountMismatch,
    GeneratedFixtureRecordsMismatch,
    InvalidGeneratedSource(StarfieldSourceId),
    UnsupportedPopulationFitVersion(u32),
    UnsupportedGeneratorVersion(u32),
}

impl fmt::Display for StarfieldSettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBounds(error) => error.fmt(formatter),
            Self::SourceCountExceedsLimit { count, limit } => write!(
                formatter,
                "starfield source count {count} exceeds the limit {limit}"
            ),
            Self::InvalidOriginDistanceRange => write!(
                formatter,
                "starfield origin distance range must be finite, nonnegative, and ordered"
            ),
            Self::InvalidBackgroundDistanceRange => write!(
                formatter,
                "starfield source distance range must be finite, positive, and ordered"
            ),
            Self::BackgroundDistanceInsidePlayableBoundary => write!(
                formatter,
                "starfield source distance range begins inside the playable sphere or its background gap"
            ),
            Self::InvalidOriginPlacement => {
                write!(
                    formatter,
                    "starfield origin placement is invalid for its settings"
                )
            }
            Self::GeneratedSourceCountMismatch => {
                write!(
                    formatter,
                    "generated starfield source count does not match settings"
                )
            }
            Self::GeneratedFixtureRecordsMismatch => {
                write!(
                    formatter,
                    "generated starfield fixtures do not match the fixed catalog"
                )
            }
            Self::InvalidGeneratedSource(id) => {
                write!(formatter, "generated starfield source {} is invalid", id.0)
            }
            Self::UnsupportedGeneratorVersion(version) => write!(
                formatter,
                "unsupported starfield generator version {version}"
            ),
            Self::UnsupportedPopulationFitVersion(version) => write!(
                formatter,
                "unsupported starfield population-fit version {version}"
            ),
        }
    }
}

impl std::error::Error for StarfieldSettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidBounds(error) => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
