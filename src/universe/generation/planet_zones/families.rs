use super::super::super::model::{
    BodyRecord, OrbitalFamilyId, OrbitalFrameId, OrbitalFrameRecord, ResolvedGenerationConfig,
};
use super::stability::{circumbarycentric_stable_range_m, circumstellar_stable_range_m};
use super::{PlanetOrbitParent, make_parent};

/// Enumerate all configured stable families in presentation-independent deterministic order.
/// The preferred frame comes first, remaining frames follow storage order, then stars follow input order.
pub(in crate::universe::generation) fn enumerate_orbit_families(
    star_count: u8,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    preferred_frame: Option<OrbitalFrameId>,
    settings: &ResolvedGenerationConfig,
) -> Vec<PlanetOrbitParent> {
    let mut candidates = Vec::with_capacity(stars.len() + frames.len());
    if star_count == 1 {
        if let Some(star) = stars.first() {
            // Preserve the established single-star configured range and planet-count cap.
            candidates.push(PlanetOrbitParent {
                family_id: OrbitalFamilyId::Circumstellar { host: star.id },
                body: Some(star.id),
                frame: None,
                radius_range_m: settings.planet_orbit_radius_m,
                plane_reference: None,
                maximum_planet_count: settings.planet_count.max,
            });
        }
        return candidates;
    }

    if let Some(frame_id) = preferred_frame {
        append_circumbarycentric_candidate(&mut candidates, frame_id, stars, frames, settings);
    }

    for frame in frames {
        if Some(frame.id) != preferred_frame {
            append_circumbarycentric_candidate(&mut candidates, frame.id, stars, frames, settings);
        }
    }

    for star in stars {
        if let Some((radius_range_m, plane_reference)) =
            circumstellar_stable_range_m(star, stars, frames, settings)
        {
            candidates.push(make_parent(
                OrbitalFamilyId::Circumstellar { host: star.id },
                Some(star.id),
                None,
                radius_range_m,
                Some(plane_reference),
                settings,
            ));
        }
    }
    candidates
}

fn append_circumbarycentric_candidate(
    candidates: &mut Vec<PlanetOrbitParent>,
    frame_id: OrbitalFrameId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) {
    let Some((radius_range_m, plane_reference)) = circumbarycentric_stable_range_m(
        frame_id,
        settings.planet_orbit_radius_m,
        stars,
        frames,
        settings,
    ) else {
        return;
    };
    candidates.push(make_parent(
        OrbitalFamilyId::Circumbarycentric { frame: frame_id },
        None,
        Some(frame_id),
        radius_range_m,
        Some(plane_reference),
        settings,
    ));
}
