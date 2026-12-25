use super::super::super::model::{
    BodyKind, BodyRecord, HabitabilityScreenSettings, OrbitElements, OrbitalFamilyId,
    OrbitalFamilyScreen, PlanetHabitabilityAssessment, ResolvedGenerationConfig,
};
use super::super::super::orbit::OrbitEvaluationError;
use super::HabitabilityScreenGenerationError;
use super::grid::{cell_index, project_to_plane};

pub(super) fn assess_generated_planets(
    planets: &[BodyRecord],
    family_screens: &[OrbitalFamilyScreen],
    stars: &[BodyRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<Vec<PlanetHabitabilityAssessment>, HabitabilityScreenGenerationError> {
    let mut assessments = Vec::with_capacity(planets.len());

    for planet in planets {
        if !matches!(planet.kind, BodyKind::RockyPlanet | BodyKind::GasGiant) {
            return Err(HabitabilityScreenGenerationError::PlanetFamilyMismatch(
                planet.id,
            ));
        }
        let family_id = planet_family_id(planet).ok_or(
            HabitabilityScreenGenerationError::MissingPlanetFamily(planet.id),
        )?;
        let orbit = planet
            .orbit
            .ok_or(HabitabilityScreenGenerationError::MissingPlanetOrbit(
                planet.id,
            ))?;
        if !orbit.is_valid() {
            return Err(HabitabilityScreenGenerationError::Orbit(
                OrbitEvaluationError::InvalidElements,
            ));
        }

        let family = family_screens
            .iter()
            .find(|candidate| candidate.id == family_id);
        let stable_family_orbit = family.is_some_and(|family| {
            full_orbit_is_stable(
                family,
                family_id,
                orbit,
                stars,
                settings.planet_eccentricity.max,
            )
        });
        let orbit_flux_coverage = if stable_family_orbit {
            let family = family.expect("stable family requires its generated screen");
            Some(orbit_flux_coverage(
                orbit,
                family,
                settings.habitability_screen,
            )?)
        } else {
            None
        };
        assessments.push(PlanetHabitabilityAssessment {
            planet_id: planet.id,
            family_id,
            stable_family_orbit,
            orbit_flux_coverage,
        });
    }
    Ok(assessments)
}

fn planet_family_id(planet: &BodyRecord) -> Option<OrbitalFamilyId> {
    match (planet.parent, planet.parent_frame) {
        (Some(host), None) => Some(OrbitalFamilyId::Circumstellar { host }),
        (None, Some(frame)) => Some(OrbitalFamilyId::Circumbarycentric { frame }),
        _ => None,
    }
}

fn full_orbit_is_stable(
    family: &OrbitalFamilyScreen,
    family_id: OrbitalFamilyId,
    orbit: OrbitElements,
    stars: &[BodyRecord],
    maximum_eccentricity: f64,
) -> bool {
    // Enumerated family intervals contract the unadjusted limits for the configured maximum
    // eccentricity. A planet below that eccentricity and inside the interval therefore keeps
    // its complete periapsis-to-apoapsis envelope within those family limits.
    if !family
        .stable_semi_major_axis_range_m
        .contains(orbit.semi_major_axis_m)
        || orbit.eccentricity > maximum_eccentricity
    {
        return false;
    }

    if let OrbitalFamilyId::Circumstellar { host } = family_id {
        let Some(star) = stars.iter().find(|candidate| candidate.id == host) else {
            return false;
        };
        let periastron_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
        let minimum_clearance_m = 3.0 * star.radius_m;
        if !periastron_m.is_finite() || periastron_m < minimum_clearance_m {
            return false;
        }
    }

    true
}

pub(super) fn orbit_flux_coverage(
    orbit: OrbitElements,
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
) -> Result<f64, HabitabilityScreenGenerationError> {
    let sample_count = usize::from(settings.stellar_phase_samples);
    let mut in_range_samples = 0;
    for sample_index in 0..sample_count {
        let mean_anomaly_rad = orbit.mean_anomaly_at_epoch_rad
            + std::f64::consts::TAU * sample_index as f64 / sample_count as f64;
        let position_m = orbit.position_at_mean_anomaly(mean_anomaly_rad)?;
        let (x_m, y_m) = project_to_plane(family.plane_reference, position_m);
        let Some(index) = cell_index(family, settings, x_m, y_m) else {
            continue;
        };
        let Some(cell) = family.cells.get(index) else {
            return Err(HabitabilityScreenGenerationError::InvalidFamilyGeometry(
                family.id,
            ));
        };
        if cell.within_flux_range {
            in_range_samples += 1;
        }
    }
    Ok(in_range_samples as f64 / sample_count as f64)
}
