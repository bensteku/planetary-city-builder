use super::super::super::model::{
    BodyId, BodyRecord, OrbitElements, OrbitalFrameId, OrbitalFrameRecord,
    ResolvedGenerationConfig, ValueRange,
};

pub(super) fn circumbarycentric_stable_range_m(
    frame_id: OrbitalFrameId,
    configured_range_m: ValueRange,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Option<(ValueRange, OrbitElements)> {
    let frame = frames.iter().find(|frame| frame.id == frame_id)?;
    let reference_orbit = frame.relative_orbit?;
    let (first_mass_kg, second_mass_kg) = frame_child_masses(frame_id, stars, frames)?;
    let inner_limit_m =
        circumbinary_critical_radius_m(reference_orbit, first_mass_kg, second_mass_kg)?
            * (1.0 + settings.planetary_orbits.stability_margin)
            / (1.0 - settings.planet_eccentricity.max);
    let outer_limit_m = outer_companion_limit_m(frame, stars, frames)
        .map(|limit| {
            limit * (1.0 - settings.planetary_orbits.stability_margin)
                / (1.0 + settings.planet_eccentricity.max)
        })
        .unwrap_or(configured_range_m.max);
    let range = intersect_range(
        configured_range_m,
        ValueRange::new(inner_limit_m, outer_limit_m),
    )?;
    Some((range, reference_orbit))
}

pub(super) fn circumstellar_stable_range_m(
    host: &BodyRecord,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Option<(ValueRange, OrbitElements)> {
    let host_frame = frames
        .iter()
        .find(|frame| Some(frame.id) == host.parent_frame)?;
    let host_orbit = host_frame.relative_orbit?;
    let companion_mass_kg = frame_sibling_mass(host_frame, Some(host.id), None, stars, frames)?;
    let mut outer_limit_m =
        circumstellar_critical_radius_m(host_orbit, host.mass_kg, companion_mass_kg)?;
    if let Some(parent_frame_id) = host_frame.parent_frame {
        let parent_frame = frames.iter().find(|frame| frame.id == parent_frame_id)?;
        let parent_orbit = parent_frame.relative_orbit?;
        let distant_companion_mass_kg =
            frame_sibling_mass(parent_frame, None, Some(host_frame.id), stars, frames)?;
        let subsystem_stable_radius_m = circumstellar_critical_radius_m(
            parent_orbit,
            host_frame.mass_kg,
            distant_companion_mass_kg,
        )?;
        let host_barycentric_extent_m = host
            .orbit
            .map(|orbit| orbit.semi_major_axis_m * (1.0 + orbit.eccentricity))?;
        outer_limit_m = outer_limit_m.min(subsystem_stable_radius_m - host_barycentric_extent_m);
    }
    outer_limit_m *= (1.0 - settings.planetary_orbits.stability_margin)
        / (1.0 + settings.planet_eccentricity.max);
    let inner_limit_m = (3.0 * host.radius_m) / (1.0 - settings.planet_eccentricity.max);
    let range = intersect_range(
        settings.planetary_orbits.circumstellar_semi_major_axis_m,
        ValueRange::new(inner_limit_m, outer_limit_m),
    )?;
    Some((range, host.orbit?))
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
    let sibling_mass_kg = frame_sibling_mass(parent, None, Some(frame.id), stars, frames)?;
    circumstellar_critical_radius_m(orbit, frame.mass_kg, sibling_mass_kg)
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
