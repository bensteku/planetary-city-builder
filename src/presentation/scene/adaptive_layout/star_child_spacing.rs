use super::super::{apparent_extent::rendered_body_extent, state::PresentationState};
use super::{
    ADAPTIVE_CONTEXT_GAP_FRACTION, ADAPTIVE_CONTEXT_MIN_GAP, MAX_ADAPTIVE_CONTEXT_SPACING_SCALE,
    disjoint_band_gap, mapped_orbit_band,
};
use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, BodyRecord};
use bevy::prelude::Query;

/// Keep a focused star's own planetary sibling orbits separated through adaptive zoom blending.
pub(super) fn star_child_planet_spacing_target(
    star_index: usize,
    star: &BodyRecord,
    display_scale: &DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    if !star.kind.is_system_center() {
        return 1.0;
    }
    let Some(star_link) = presentation.bodies.get(star_index) else {
        return 1.0;
    };
    let star_extent = rendered_body_extent(star, star_link.presentation_radius);

    let mut target_scale = 1.0_f32;
    for (first_index, first_link) in presentation.bodies.iter().enumerate() {
        if first_link.parent_index != Some(star_index)
            || !matches!(first_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
        {
            continue;
        }
        let Ok(first_body) = body_records.get(first_link.domain_entity) else {
            continue;
        };
        let Some(first_orbit) = first_body.orbit else {
            continue;
        };
        let first_band = mapped_orbit_band(
            display_scale,
            first_body,
            first_link,
            first_orbit.semi_major_axis_m,
            first_orbit.eccentricity,
        );
        let first_extent = rendered_body_extent(first_body, first_link.presentation_radius);
        if let Some(required_scale) =
            required_spacing_scale(star_extent + first_extent, first_band.0)
        {
            target_scale = target_scale.max(required_scale);
        }

        for second_link in presentation.bodies.iter().skip(first_index + 1) {
            if second_link.parent_index != Some(star_index)
                || !matches!(second_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
            {
                continue;
            }
            let Ok(second_body) = body_records.get(second_link.domain_entity) else {
                continue;
            };
            let Some(second_orbit) = second_body.orbit else {
                continue;
            };
            let second_band = mapped_orbit_band(
                display_scale,
                second_body,
                second_link,
                second_orbit.semi_major_axis_m,
                second_orbit.eccentricity,
            );
            let Some(radial_gap) = disjoint_band_gap(first_band, second_band) else {
                continue;
            };
            let combined_extent =
                first_extent + rendered_body_extent(second_body, second_link.presentation_radius);
            if let Some(required_scale) = required_spacing_scale(combined_extent, radial_gap) {
                target_scale = target_scale.max(required_scale);
            }
        }
    }

    target_scale.clamp(1.0, MAX_ADAPTIVE_CONTEXT_SPACING_SCALE)
}

fn required_spacing_scale(combined_extent: f32, radial_gap: f32) -> Option<f32> {
    if !combined_extent.is_finite() || !radial_gap.is_finite() || radial_gap <= f32::EPSILON {
        return None;
    }
    let visual_gap =
        (combined_extent * ADAPTIVE_CONTEXT_GAP_FRACTION).max(ADAPTIVE_CONTEXT_MIN_GAP);
    Some((combined_extent + visual_gap) / radial_gap)
}

#[cfg(test)]
mod tests {
    use super::required_spacing_scale;

    #[test]
    fn focused_star_clearance_includes_the_host_and_child_radii() {
        let star_and_planet_extent = 0.75 + 0.45;
        let periapsis = 0.5;
        let scale = required_spacing_scale(star_and_planet_extent, periapsis).unwrap();
        let required_clearance = star_and_planet_extent + star_and_planet_extent * 0.12;

        assert!(scale * periapsis >= required_clearance);
    }

    #[test]
    fn sibling_clearance_uses_fixed_adaptive_radii() {
        let first_adaptive_radius = 0.8;
        let second_adaptive_radius = 0.45;
        let radial_gap = 0.3;
        let scale =
            required_spacing_scale(first_adaptive_radius + second_adaptive_radius, radial_gap)
                .unwrap();

        assert!(scale * radial_gap >= (first_adaptive_radius + second_adaptive_radius) * 1.12);
    }
}
