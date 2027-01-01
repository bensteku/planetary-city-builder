use bevy::math::Vec4;
use bevy::prelude::Query;

use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{
    BodyKind, BodyRecord, MAX_PLANETS, OrbitalFamilyId, OrbitalFamilyScreen, OrbitalPosition,
};

use super::super::PresentationState;

pub(super) const MAX_LAYOUT_KNOTS: usize = MAX_PLANETS as usize;

/// Stores [physical radius in metres, mapped display radius, lane scale, reserved].
pub(super) fn family_layout_knots(
    family: &OrbitalFamilyScreen,
    presentation: &PresentationState,
    display_scale: &DisplayScale,
    body_records: &Query<&BodyRecord>,
) -> [Vec4; MAX_LAYOUT_KNOTS] {
    let mut knots = [Vec4::ZERO; MAX_LAYOUT_KNOTS];
    if display_scale.mode_weight(ScaleMode::Presentation) <= 0.0 {
        return knots;
    }

    let (parent_body_index, parent_frame_index) = match family.id {
        OrbitalFamilyId::Circumstellar { host } => (
            presentation
                .bodies
                .iter()
                .position(|body| body.body_id == host),
            None,
        ),
        OrbitalFamilyId::Circumbarycentric { frame } => (
            None,
            presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == frame),
        ),
    };
    let mut knot_count = 0;
    for body_link in &presentation.bodies {
        let is_direct_family_child = match (parent_body_index, parent_frame_index) {
            (Some(parent), None) => body_link.parent_index == Some(parent),
            (None, Some(parent)) => {
                body_link.parent_index.is_none() && body_link.parent_frame_index == Some(parent)
            }
            _ => false,
        };
        if !is_direct_family_child
            || !matches!(body_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
        {
            continue;
        }
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(orbit) = body.orbit else {
            continue;
        };
        let physical_radius_m = orbit.semi_major_axis_m;
        let clearance_scale = body_link.orbit_clearance_scale;
        if !physical_radius_m.is_finite()
            || physical_radius_m <= 0.0
            || !clearance_scale.is_finite()
            || clearance_scale < 1.0
            || knot_count == MAX_LAYOUT_KNOTS
        {
            continue;
        }

        let base_display_radius = display_scale
            .map_orbital_offset_blended(
                OrbitalPosition {
                    x_m: physical_radius_m,
                    y_m: 0.0,
                    z_m: 0.0,
                },
                BodyKind::RockyPlanet,
                0.0,
                0.0,
                display_scale.blend(),
            )
            .length();
        knots[knot_count] = Vec4::new(
            physical_radius_m as f32,
            base_display_radius * clearance_scale,
            clearance_scale,
            0.0,
        );
        knot_count += 1;
    }

    knots[..knot_count].sort_by(|first, second| first.x.total_cmp(&second.x));
    knots
}

/// Applies the same clearance scale at each orbit anchor and interpolates display radii between changed scales.
pub(super) fn mapped_family_radius(
    physical_radius_m: f64,
    base_display_radius: f32,
    knots: &[Vec4; MAX_LAYOUT_KNOTS],
) -> f32 {
    let knot_count = knots.iter().take_while(|knot| knot.x > 0.0).count();
    if knot_count == 0 {
        return base_display_radius;
    }

    let physical_radius_m = physical_radius_m as f32;
    let first = knots[0];
    if physical_radius_m <= first.x {
        return base_display_radius * first.z;
    }

    let mut previous = first;
    for current in knots.iter().copied().take(knot_count).skip(1) {
        if physical_radius_m <= current.x {
            if (current.z - previous.z).abs() <= f32::EPSILON {
                return base_display_radius * previous.z;
            }
            let amount = (physical_radius_m - previous.x) / (current.x - previous.x);
            return previous.y + (current.y - previous.y) * amount;
        }
        previous = current;
    }
    base_display_radius * previous.z
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec4;

    use super::{MAX_LAYOUT_KNOTS, mapped_family_radius};

    #[test]
    fn radial_layout_mapping_hits_expanded_orbit_anchors() {
        let mut knots = [Vec4::ZERO; MAX_LAYOUT_KNOTS];
        knots[0] = Vec4::new(1.0, 2.0, 2.0, 0.0);
        knots[1] = Vec4::new(4.0, 8.0, 2.0, 0.0);
        knots[2] = Vec4::new(16.0, 40.0, 2.5, 0.0);

        assert_eq!(mapped_family_radius(1.0, 1.0, &knots), 2.0);
        assert_eq!(mapped_family_radius(4.0, 4.0, &knots), 8.0);
        assert_eq!(mapped_family_radius(10.0, 10.0, &knots), 24.0);
        assert_eq!(mapped_family_radius(20.0, 20.0, &knots), 50.0);
    }

    #[test]
    fn equal_layout_scales_preserve_the_base_radial_curve() {
        let mut knots = [Vec4::ZERO; MAX_LAYOUT_KNOTS];
        knots[0] = Vec4::new(1.0, 2.0, 2.0, 0.0);
        knots[1] = Vec4::new(4.0, 8.0, 2.0, 0.0);

        assert_eq!(mapped_family_radius(2.0, 4.0, &knots), 8.0);
    }
}
