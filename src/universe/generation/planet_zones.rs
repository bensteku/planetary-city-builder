use rand::RngExt;

use super::super::model::{
    BodyId, BodyPath, BodyRecord, MIN_PLANET_SPACING_RATIO, OrbitElements, OrbitalFamilyId,
    OrbitalFamilyKind, OrbitalFrameId, ResolvedGenerationConfig, ValueRange,
};
use super::GenerationError;
use super::orbit_layout;
use super::random::{GenerationStage, rng_for};

mod families;
mod stability;
#[cfg(test)]
mod tests;

pub(super) use families::enumerate_orbit_families;

#[derive(Clone, Copy)]
pub(super) struct PlanetOrbitParent {
    pub(super) family_id: OrbitalFamilyId,
    pub(super) body: Option<BodyId>,
    pub(super) frame: Option<OrbitalFrameId>,
    pub(super) radius_range_m: ValueRange,
    pub(super) plane_reference: Option<OrbitElements>,
    pub(super) maximum_planet_count: u8,
}

pub(super) fn choose_planet_orbit_parent(
    seed: u64,
    star_count: u8,
    stars: &[BodyRecord],
    frames: &[super::super::model::OrbitalFrameRecord],
    preferred_frame: Option<OrbitalFrameId>,
    settings: &ResolvedGenerationConfig,
) -> Result<PlanetOrbitParent, GenerationError> {
    let candidates = enumerate_orbit_families(star_count, stars, frames, preferred_frame, settings);
    if star_count == 1 {
        return candidates
            .into_iter()
            .next()
            .ok_or(GenerationError::NoStablePlanetOrbitZone);
    }

    let circumstellar_count = candidates
        .iter()
        .filter(|candidate| candidate.family_id.kind() == OrbitalFamilyKind::Circumstellar)
        .count();
    let mut architecture_rng = rng_for(
        seed,
        BodyPath::Star,
        GenerationStage::PlanetOrbitArchitecture,
    );
    let select_circumstellar =
        architecture_rng.random_bool(settings.planetary_orbits.circumstellar_probability);
    if select_circumstellar && circumstellar_count > 0 {
        let index = architecture_rng.random_range(0..circumstellar_count);
        return circumstellar_candidate_at(&candidates, index)
            .ok_or(GenerationError::NoStablePlanetOrbitZone);
    }
    if let Some(candidate) = candidates
        .iter()
        .find(|candidate| candidate.family_id.kind() == OrbitalFamilyKind::Circumbarycentric)
    {
        return Ok(*candidate);
    }
    if circumstellar_count > 0 {
        let index = architecture_rng.random_range(0..circumstellar_count);
        return circumstellar_candidate_at(&candidates, index)
            .ok_or(GenerationError::NoStablePlanetOrbitZone);
    }
    Err(GenerationError::NoStablePlanetOrbitZone)
}

fn circumstellar_candidate_at(
    candidates: &[PlanetOrbitParent],
    selected_index: usize,
) -> Option<PlanetOrbitParent> {
    candidates
        .iter()
        .filter(|candidate| candidate.family_id.kind() == OrbitalFamilyKind::Circumstellar)
        .nth(selected_index)
        .copied()
}

fn make_parent(
    family_id: OrbitalFamilyId,
    body: Option<BodyId>,
    frame: Option<OrbitalFrameId>,
    radius_range_m: ValueRange,
    plane_reference: Option<OrbitElements>,
    settings: &ResolvedGenerationConfig,
) -> PlanetOrbitParent {
    PlanetOrbitParent {
        family_id,
        body,
        frame,
        radius_range_m,
        plane_reference,
        maximum_planet_count: planet_capacity(radius_range_m, settings),
    }
}

fn planet_capacity(range: ValueRange, settings: &ResolvedGenerationConfig) -> u8 {
    let required_ratio = MIN_PLANET_SPACING_RATIO * (1.0 + settings.planet_eccentricity.max)
        / (1.0 - settings.planet_eccentricity.max);
    if !required_ratio.is_finite() || required_ratio <= 1.0 {
        return 0;
    }
    (1..=settings.planet_count.max)
        .take_while(|count| {
            let log_step = (range.max.ln() - range.min.ln()) / (f64::from(*count) + 1.0);
            0.8 * log_step >= required_ratio.ln()
        })
        .last()
        .unwrap_or(1)
}

pub(super) fn planet_plane(
    seed: u64,
    planet_index: u8,
    parent: PlanetOrbitParent,
    settings: &ResolvedGenerationConfig,
) -> (f64, f64) {
    let Some(reference) = parent.plane_reference else {
        let mut rng = rng_for(
            seed,
            super::super::model::BodyPath::Planet {
                index: planet_index,
            },
            GenerationStage::PlanetOrbitPlane,
        );
        return (
            super::random::sample_range(&mut rng, settings.planet_inclination_rad),
            rng.random_range(0.0..std::f64::consts::TAU),
        );
    };
    let mut rng = rng_for(
        seed,
        super::super::model::BodyPath::Planet {
            index: planet_index,
        },
        GenerationStage::PlanetOrbitPlane,
    );
    let tilt =
        super::random::sample_range(&mut rng, settings.planetary_orbits.orbital_plane_tilt_rad);
    orbit_layout::sample_minor_moon_plane_at_tilt(
        orbit_layout::orbit_pole_system(
            reference.inclination_rad,
            reference.longitude_ascending_node_rad,
        )
        .to_array(),
        &mut rng,
        tilt,
    )
    .unwrap_or((
        reference.inclination_rad,
        reference.longitude_ascending_node_rad,
    ))
}
