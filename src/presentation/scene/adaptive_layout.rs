use super::apparent_extent::rendered_body_extent;
use super::state::{PresentationBody, PresentationState};
use crate::presentation::{
    DisplayScale,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord, OrbitalPosition};
use bevy::prelude::Query;

#[path = "adaptive_layout/star_child_spacing.rs"]
mod star_child_spacing;

use star_child_spacing::star_child_planet_spacing_target;

const ADAPTIVE_CONTEXT_GAP_FRACTION: f32 = 0.12;
const ADAPTIVE_CONTEXT_MIN_GAP: f32 = 0.08;
const MAX_ADAPTIVE_CONTEXT_SPACING_SCALE: f32 = 16.0;

pub(super) fn adaptive_focus_context_spacing_target(
    display_scale: &DisplayScale,
    navigation: &NavigationState,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    if !matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    ) {
        return 1.0;
    }
    let Some(focused_id) = navigation.selected_body else {
        return 1.0;
    };
    let Some(focused_link) = presentation
        .bodies
        .iter()
        .find(|body| body.body_id == focused_id)
    else {
        return 1.0;
    };
    if focused_link.kind == BodyKind::MinorMoon {
        return 1.0;
    }
    let Ok(focused_body) = body_records.get(focused_link.domain_entity) else {
        return 1.0;
    };

    let context_id = if matches!(
        focused_body.kind,
        BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
    ) {
        let Some(parent_id) = focused_body.parent else {
            return 1.0;
        };
        parent_id
    } else {
        focused_id
    };
    let Some(context_index) = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == context_id)
    else {
        return 1.0;
    };
    let Some(context_link) = presentation.bodies.get(context_index) else {
        return 1.0;
    };
    let Ok(context_body) = body_records.get(context_link.domain_entity) else {
        return 1.0;
    };
    let has_body_parent = context_link.parent_index.is_some();
    let has_frame_parent = context_link.parent_frame_index.is_some();
    if !has_body_parent && !has_frame_parent {
        return star_child_planet_spacing_target(
            context_index,
            context_body,
            display_scale,
            presentation,
            body_records,
        );
    }
    let Some(context_orbit) = context_body.orbit else {
        return star_child_planet_spacing_target(
            context_index,
            context_body,
            display_scale,
            presentation,
            body_records,
        );
    };

    let context_extent = rendered_body_extent(context_body, context_link.presentation_radius);
    let context_band = mapped_orbit_band(
        display_scale,
        context_body,
        context_link,
        context_orbit.semi_major_axis_m,
        context_orbit.eccentricity,
    );

    let mut target_scale = 1.0_f32;
    for candidate_link in &presentation.bodies {
        let is_same_body_parent_sibling =
            has_body_parent && candidate_link.parent_index == context_link.parent_index;
        let is_same_frame_sibling = has_frame_parent
            && candidate_link.parent_frame_index == context_link.parent_frame_index
            && candidate_link.parent_index.is_none();
        let is_direct_parent = context_body.parent == Some(candidate_link.body_id);
        let is_central_star = candidate_link.kind.is_system_center()
            && candidate_link.parent_frame_index.is_none()
            && candidate_link.parent_index.is_none();
        if candidate_link.body_id == context_id
            || (!is_same_body_parent_sibling
                && !is_same_frame_sibling
                && !is_direct_parent
                && !is_central_star)
        {
            continue;
        }
        let Ok(candidate_body) = body_records.get(candidate_link.domain_entity) else {
            continue;
        };
        // A body's own orbit is measured from its parent. Treat a direct parent as the origin
        // of that orbit instead of comparing the parent's unrelated orbit around its own parent.
        let candidate_band =
            if is_direct_parent || is_central_star && candidate_body.orbit.is_none() {
                (0.0, 0.0)
            } else {
                candidate_body.orbit.map_or((0.0, 0.0), |orbit| {
                    mapped_orbit_band(
                        display_scale,
                        candidate_body,
                        candidate_link,
                        orbit.semi_major_axis_m,
                        orbit.eccentricity,
                    )
                })
            };
        let Some(radial_gap) = disjoint_band_gap(context_band, candidate_band) else {
            // A shared radial band cannot be separated by uniformly scaling the system frame.
            continue;
        };
        if radial_gap <= f32::EPSILON {
            continue;
        }

        let candidate_extent =
            rendered_body_extent(candidate_body, candidate_link.presentation_radius);
        let combined_extent = context_extent + candidate_extent;
        let visual_gap =
            (combined_extent * ADAPTIVE_CONTEXT_GAP_FRACTION).max(ADAPTIVE_CONTEXT_MIN_GAP);
        target_scale = target_scale.max((combined_extent + visual_gap) / radial_gap);
    }

    target_scale = target_scale.max(star_child_planet_spacing_target(
        context_index,
        context_body,
        display_scale,
        presentation,
        body_records,
    ));

    target_scale.clamp(1.0, MAX_ADAPTIVE_CONTEXT_SPACING_SCALE)
}

fn mapped_orbit_band(
    display_scale: &DisplayScale,
    body: &BodyRecord,
    link: &PresentationBody,
    semi_major_axis_m: f64,
    eccentricity: f64,
) -> (f32, f32) {
    let mapping_kind = if body.kind.is_system_center() {
        BodyKind::RockyPlanet
    } else {
        body.kind
    };
    let periapsis = OrbitalPosition {
        x_m: semi_major_axis_m * (1.0 - eccentricity),
        y_m: 0.0,
        z_m: 0.0,
    };
    let apoapsis = OrbitalPosition {
        x_m: semi_major_axis_m * (1.0 + eccentricity),
        y_m: 0.0,
        z_m: 0.0,
    };
    let map_radius = |offset| {
        display_scale
            .map_orbital_offset_blended(
                offset,
                mapping_kind,
                0.0,
                link.presentation_radius,
                display_scale.blend(),
            )
            .length()
    };
    (map_radius(periapsis), map_radius(apoapsis))
}

fn disjoint_band_gap(first: (f32, f32), second: (f32, f32)) -> Option<f32> {
    if first.0 > second.1 {
        Some(first.0 - second.1)
    } else if second.0 > first.1 {
        Some(second.0 - first.1)
    } else {
        None
    }
}
