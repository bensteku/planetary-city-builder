use rand::RngExt;

use super::super::model::{
    BodyId, BodyRecord, MIN_PLANET_SPACING_RATIO, OrbitElements, OrbitalFrameId,
    OrbitalFrameRecord, ResolvedGenerationConfig, ValueRange,
};
use super::GenerationError;
use super::orbit_layout;
use super::random::{GenerationStage, rng_for};

#[derive(Clone, Copy)]
pub(super) struct PlanetOrbitParent {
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
    frames: &[OrbitalFrameRecord],
    preferred_frame: Option<OrbitalFrameId>,
    settings: &ResolvedGenerationConfig,
) -> Result<PlanetOrbitParent, GenerationError> {
    if star_count == 1 {
        return Ok(PlanetOrbitParent {
            body: Some(stars[0].id),
            frame: None,
            radius_range_m: settings.planet_orbit_radius_m,
            plane_reference: None,
            maximum_planet_count: settings.planet_count.max,
        });
    }

    let mut frame_candidates = Vec::with_capacity(2);
    if let Some(frame_id) = preferred_frame
        && let Some(candidate) = circumbarycentric_parent(
            frame_id,
            settings.planet_orbit_radius_m,
            stars,
            frames,
            settings,
        )
    {
        frame_candidates.push(candidate);
    }
    let root_frame = frames.first().map(|frame| frame.id);
    if star_count == 3
        && root_frame != preferred_frame
        && let Some(frame_id) = root_frame
        && let Some(candidate) = circumbarycentric_parent(
            frame_id,
            settings.planet_orbit_radius_m,
            stars,
            frames,
            settings,
        )
    {
        frame_candidates.push(candidate);
    }

    let mut circumstellar_candidates = stars
        .iter()
        .filter_map(|star| circumstellar_parent(star, stars, frames, settings))
        .collect::<Vec<_>>();
    let mut architecture_rng = rng_for(
        seed,
        super::super::model::BodyPath::Star,
        GenerationStage::PlanetOrbitArchitecture,
    );
    let select_circumstellar =
        architecture_rng.random_bool(settings.planetary_orbits.circumstellar_probability);
    if select_circumstellar && !circumstellar_candidates.is_empty() {
        let index = architecture_rng.random_range(0..circumstellar_candidates.len());
        return Ok(circumstellar_candidates.swap_remove(index));
    }
    if let Some(candidate) = frame_candidates.first().copied() {
        return Ok(candidate);
    }
    if !circumstellar_candidates.is_empty() {
        let index = architecture_rng.random_range(0..circumstellar_candidates.len());
        return Ok(circumstellar_candidates.swap_remove(index));
    }
    Err(GenerationError::NoStablePlanetOrbitZone)
}

fn circumbarycentric_parent(
    frame_id: OrbitalFrameId,
    configured_range: ValueRange,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Option<PlanetOrbitParent> {
    let frame = frames.iter().find(|frame| frame.id == frame_id)?;
    let orbit = frame.relative_orbit?;
    let (first_mass, second_mass) = frame_child_masses(frame_id, stars, frames)?;
    let inner_limit = circumbinary_critical_radius_m(orbit, first_mass, second_mass)?
        * (1.0 + settings.planetary_orbits.stability_margin)
        / (1.0 - settings.planet_eccentricity.max);
    let outer_limit = outer_companion_limit_m(frame, stars, frames)
        .map(|limit| {
            limit * (1.0 - settings.planetary_orbits.stability_margin)
                / (1.0 + settings.planet_eccentricity.max)
        })
        .unwrap_or(configured_range.max);
    let radius_range =
        intersect_range(configured_range, ValueRange::new(inner_limit, outer_limit))?;
    Some(make_parent(
        None,
        Some(frame_id),
        radius_range,
        Some(orbit),
        settings,
    ))
}

fn circumstellar_parent(
    host: &BodyRecord,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Option<PlanetOrbitParent> {
    let host_frame = frames
        .iter()
        .find(|frame| Some(frame.id) == host.parent_frame)?;
    let host_orbit = host_frame.relative_orbit?;
    let companion_mass = frame_sibling_mass(host_frame, Some(host.id), None, stars, frames)?;
    let mut outer_limit =
        circumstellar_critical_radius_m(host_orbit, host.mass_kg, companion_mass)?;
    if let Some(parent_frame_id) = host_frame.parent_frame {
        let parent_frame = frames.iter().find(|frame| frame.id == parent_frame_id)?;
        let parent_orbit = parent_frame.relative_orbit?;
        let distant_companion_mass =
            frame_sibling_mass(parent_frame, None, Some(host_frame.id), stars, frames)?;
        let subsystem_stable_radius = circumstellar_critical_radius_m(
            parent_orbit,
            host_frame.mass_kg,
            distant_companion_mass,
        )?;
        let host_barycentric_extent = host
            .orbit
            .map(|orbit| orbit.semi_major_axis_m * (1.0 + orbit.eccentricity))?;
        outer_limit = outer_limit.min(subsystem_stable_radius - host_barycentric_extent);
    }
    outer_limit *= (1.0 - settings.planetary_orbits.stability_margin)
        / (1.0 + settings.planet_eccentricity.max);
    let inner_limit = (3.0 * host.radius_m) / (1.0 - settings.planet_eccentricity.max);
    let radius_range = intersect_range(
        settings.planetary_orbits.circumstellar_semi_major_axis_m,
        ValueRange::new(inner_limit, outer_limit),
    )?;
    Some(make_parent(
        Some(host.id),
        None,
        radius_range,
        host.orbit,
        settings,
    ))
}

fn make_parent(
    body: Option<BodyId>,
    frame: Option<OrbitalFrameId>,
    radius_range_m: ValueRange,
    plane_reference: Option<OrbitElements>,
    settings: &ResolvedGenerationConfig,
) -> PlanetOrbitParent {
    PlanetOrbitParent {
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

fn frame_child_masses(
    frame_id: OrbitalFrameId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Option<(f64, f64)> {
    let mut masses = stars
        .iter()
        .filter(|star| star.parent_frame == Some(frame_id))
        .map(|star| star.mass_kg)
        .chain(
            frames
                .iter()
                .filter(|frame| frame.parent_frame == Some(frame_id))
                .map(|frame| frame.mass_kg),
        );
    let first = masses.next()?;
    let second = masses.next()?;
    masses.next().is_none().then_some((first, second))
}

fn frame_sibling_mass(
    frame: &OrbitalFrameRecord,
    child_body_id: Option<BodyId>,
    child_frame_id: Option<OrbitalFrameId>,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Option<f64> {
    let mut siblings = stars
        .iter()
        .filter(|star| star.parent_frame == Some(frame.id) && Some(star.id) != child_body_id)
        .map(|star| star.mass_kg)
        .chain(
            frames
                .iter()
                .filter(|candidate| {
                    candidate.parent_frame == Some(frame.id) && Some(candidate.id) != child_frame_id
                })
                .map(|candidate| candidate.mass_kg),
        );
    siblings.next()
}

fn outer_companion_limit_m(
    frame: &OrbitalFrameRecord,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Option<f64> {
    let parent_id = frame.parent_frame?;
    let parent = frames.iter().find(|candidate| candidate.id == parent_id)?;
    let orbit = parent.relative_orbit?;
    let sibling_mass = frame_sibling_mass(parent, None, Some(frame.id), stars, frames)?;
    circumstellar_critical_radius_m(orbit, frame.mass_kg, sibling_mass)
}

fn circumbinary_critical_radius_m(
    orbit: OrbitElements,
    first_mass_kg: f64,
    second_mass_kg: f64,
) -> Option<f64> {
    let total_mass_kg = first_mass_kg + second_mass_kg;
    if !total_mass_kg.is_finite() || total_mass_kg <= 0.0 {
        return None;
    }
    let mass_ratio = first_mass_kg.min(second_mass_kg) / total_mass_kg;
    let eccentricity = orbit.eccentricity;
    let factor = 1.60 + 5.10 * eccentricity - 2.22 * eccentricity.powi(2) + 4.12 * mass_ratio
        - 4.27 * eccentricity * mass_ratio
        - 5.09 * mass_ratio.powi(2)
        + 4.61 * eccentricity.powi(2) * mass_ratio.powi(2);
    positive_radius(orbit.semi_major_axis_m * factor)
}

fn circumstellar_critical_radius_m(
    orbit: OrbitElements,
    host_mass_kg: f64,
    companion_mass_kg: f64,
) -> Option<f64> {
    let total_mass_kg = host_mass_kg + companion_mass_kg;
    if !total_mass_kg.is_finite() || total_mass_kg <= 0.0 {
        return None;
    }
    let mass_ratio = companion_mass_kg / total_mass_kg;
    let eccentricity = orbit.eccentricity;
    let factor = 0.464 - 0.380 * mass_ratio - 0.631 * eccentricity
        + 0.586 * mass_ratio * eccentricity
        + 0.150 * eccentricity.powi(2)
        - 0.198 * mass_ratio * eccentricity.powi(2);
    positive_radius(orbit.semi_major_axis_m * factor)
}

fn positive_radius(radius_m: f64) -> Option<f64> {
    (radius_m.is_finite() && radius_m > 0.0).then_some(radius_m)
}

fn intersect_range(first: ValueRange, second: ValueRange) -> Option<ValueRange> {
    let minimum = first.min.max(second.min);
    let maximum = first.max.min(second.max);
    (minimum.is_finite() && maximum.is_finite() && maximum >= minimum)
        .then_some(ValueRange::new(minimum, maximum))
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
