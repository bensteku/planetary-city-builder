use std::fmt;

use super::super::model::{
    BodyId, BodyKind, BodyRecord, CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT,
    HabitabilityScreenSettingsError, MAX_STARS, OrbitalFamilyId, OrbitalFamilyKind,
    OrbitalFamilyScreen, OrbitalFrameRecord, PlanetHabitabilityAssessment,
    ResolvedGenerationConfig,
};
use super::super::orbit::OrbitEvaluationError;
use super::planet_zones::enumerate_orbit_families;

mod family_grid;
mod flux;
mod grid;
mod phase;
mod planet_assessment;
mod sweep_mask;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HabitabilityScreenGenerationError {
    InvalidSettings(HabitabilityScreenSettingsError),
    InvalidStellarProperties(BodyId),
    InvalidOrbitalHierarchy,
    InvalidFamilyGeometry(OrbitalFamilyId),
    MissingFamilyCenter(OrbitalFamilyId),
    MissingPlanetFamily(BodyId),
    PlanetFamilyMismatch(BodyId),
    MissingPlanetOrbit(BodyId),
    Orbit(OrbitEvaluationError),
}

impl fmt::Display for HabitabilityScreenGenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSettings(error) => error.fmt(formatter),
            Self::InvalidStellarProperties(id) => {
                write!(formatter, "star {id} has invalid radius or luminosity")
            }
            Self::InvalidOrbitalHierarchy => {
                write!(formatter, "stellar hierarchy is incomplete or inconsistent")
            }
            Self::InvalidFamilyGeometry(id) => {
                write!(
                    formatter,
                    "orbital family {id:?} has an invalid extent or reference plane"
                )
            }
            Self::MissingFamilyCenter(id) => {
                write!(formatter, "orbital family {id:?} has no generated center")
            }
            Self::MissingPlanetFamily(id) => {
                write!(
                    formatter,
                    "planet {id} has no selected stable orbital family"
                )
            }
            Self::PlanetFamilyMismatch(id) => {
                write!(
                    formatter,
                    "planet {id} does not orbit its selected family center"
                )
            }
            Self::MissingPlanetOrbit(id) => write!(formatter, "planet {id} has no orbit"),
            Self::Orbit(error) => error.fmt(formatter),
        }
    }
}

pub(super) fn assess_generated_planets(
    planets: &[BodyRecord],
    family_screens: &[OrbitalFamilyScreen],
    stars: &[BodyRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<Vec<PlanetHabitabilityAssessment>, HabitabilityScreenGenerationError> {
    planet_assessment::assess_generated_planets(planets, family_screens, stars, settings)
}

impl std::error::Error for HabitabilityScreenGenerationError {}

impl From<OrbitEvaluationError> for HabitabilityScreenGenerationError {
    fn from(error: OrbitEvaluationError) -> Self {
        Self::Orbit(error)
    }
}

#[derive(Clone, Copy)]
enum FamilyCenter {
    Star(usize),
    Frame(usize),
}

/// Evaluate every configured stable orbital family into a bounded square flux grid.
///
/// This is a headless generation operation. It does not create presentation entities.
pub(super) fn evaluate_orbital_family_screens(
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<Vec<OrbitalFamilyScreen>, HabitabilityScreenGenerationError> {
    let screen_settings = settings.habitability_screen;
    screen_settings
        .validate()
        .map_err(HabitabilityScreenGenerationError::InvalidSettings)?;
    if !settings.planet_eccentricity.max.is_finite()
        || settings.planet_eccentricity.max < 0.0
        || settings.planet_eccentricity.max >= 1.0
        || frames.len() > usize::from(MAX_STARS - 1)
    {
        return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
    }
    let star_count = u8::try_from(stars.len())
        .ok()
        .filter(|count| *count <= MAX_STARS)
        .ok_or(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy)?;
    if stars.iter().any(|star| !star.kind.is_system_center()) {
        return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
    }

    let candidates = enumerate_orbit_families(star_count, stars, frames, None, settings);
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let stellar_sources = flux::stellar_sources(stars)?;
    let phase_samples =
        phase::evaluate_phase_ensemble(stars, frames, screen_settings.stellar_phase_samples)?;
    let circumstellar_families = candidates
        .iter()
        .copied()
        .filter(|candidate| candidate.family_id.kind() == OrbitalFamilyKind::Circumstellar)
        .collect::<Vec<_>>();
    let has_circumbarycentric_family = candidates
        .iter()
        .any(|candidate| candidate.family_id.kind() == OrbitalFamilyKind::Circumbarycentric);
    let sweep_phase_samples = if !circumstellar_families.is_empty() && has_circumbarycentric_family
    {
        phase::evaluate_phase_lattice(stars, frames, CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT)?
    } else {
        Vec::new()
    };

    let family_grid_context = family_grid::FamilyGridContext {
        stars,
        frames,
        stellar_sources: &stellar_sources,
        phase_samples: &phase_samples,
        circumstellar_families: &circumstellar_families,
        sweep_phase_samples: &sweep_phase_samples,
        settings: screen_settings,
        maximum_planet_eccentricity: settings.planet_eccentricity.max,
    };
    candidates
        .iter()
        .map(|candidate| family_grid::build_family_grid(candidate, &family_grid_context))
        .collect()
}
