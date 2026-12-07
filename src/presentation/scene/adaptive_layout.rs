use super::ring_aware_orbits::moon_orbit_mapping;
use super::state::{PresentationBody, PresentationState};
use crate::presentation::{
    DisplayScale,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord, OrbitalPosition, RingGenerationOutcome};
use bevy::prelude::Query;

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
        return 1.0;
    }
    let Some(context_orbit) = context_body.orbit else {
        return 1.0;
    };

    let context_display_radius = presentation
        .display_radii
        .get(context_index)
        .copied()
        .unwrap_or(context_link.presentation_radius);
    let context_extent = focus_context_extent(
        display_scale,
        focused_body,
        focused_link,
        context_body,
        context_link,
        context_display_radius,
    );
    let context_band = mapped_orbit_band(
        display_scale,
        context_body,
        context_link,
        context_orbit.semi_major_axis_m,
        context_orbit.eccentricity,
    );

    let mut target_scale = 1.0_f32;
    for (candidate_index, candidate_link) in presentation.bodies.iter().enumerate() {
        let is_same_body_parent_sibling =
            has_body_parent && candidate_link.parent_index == context_link.parent_index;
        let is_same_frame_sibling = has_frame_parent
            && candidate_link.parent_frame_index == context_link.parent_frame_index
            && candidate_link.parent_index.is_none();
        let is_direct_parent = context_body.parent == Some(candidate_link.body_id);
        let is_central_star = candidate_link.kind == BodyKind::Star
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
        let candidate_band = candidate_body.orbit.map_or((0.0, 0.0), |orbit| {
            mapped_orbit_band(
                display_scale,
                candidate_body,
                candidate_link,
                orbit.semi_major_axis_m,
                orbit.eccentricity,
            )
        });
        let Some(radial_gap) = disjoint_band_gap(context_band, candidate_band) else {
            // A shared radial band cannot be separated by uniformly scaling the system frame.
            continue;
        };
        if radial_gap <= f32::EPSILON {
            continue;
        }

        let candidate_display_radius = presentation
            .display_radii
            .get(candidate_index)
            .copied()
            .unwrap_or(candidate_link.presentation_radius);
        let candidate_extent = rendered_body_extent(candidate_body, candidate_display_radius);
        let combined_extent = context_extent + candidate_extent;
        let visual_gap =
            (combined_extent * ADAPTIVE_CONTEXT_GAP_FRACTION).max(ADAPTIVE_CONTEXT_MIN_GAP);
        target_scale = target_scale.max((combined_extent + visual_gap) / radial_gap);
    }

    target_scale.clamp(1.0, MAX_ADAPTIVE_CONTEXT_SPACING_SCALE)
}

fn focus_context_extent(
    display_scale: &DisplayScale,
    focused_body: &BodyRecord,
    focused_link: &PresentationBody,
    context_body: &BodyRecord,
    context_link: &PresentationBody,
    context_display_radius: f32,
) -> f32 {
    let mut extent = rendered_body_extent(context_body, context_display_radius);
    if !matches!(
        focused_body.kind,
        BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
    ) {
        return extent;
    }
    let Some(orbit) = focused_body.orbit else {
        return extent;
    };
    let apoapsis = OrbitalPosition {
        x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
        y_m: 0.0,
        z_m: 0.0,
    };
    let (parent_display_radius, orbit_display_scale) = moon_orbit_mapping(
        display_scale,
        focused_body,
        context_body,
        context_link.presentation_radius,
        context_display_radius,
        focused_link.presentation_radius,
        0.0,
    );
    let moon_offset = display_scale.map_orbital_offset_blended(
        apoapsis,
        focused_body.kind,
        parent_display_radius,
        focused_link.presentation_radius,
        0.0,
    ) * orbit_display_scale;
    let moon_display_radius = focused_link.presentation_radius;
    extent = extent.max(moon_offset.length() + moon_display_radius);
    extent
}

fn rendered_body_extent(body: &BodyRecord, display_radius: f32) -> f32 {
    let ring_outer = match body.ring_generation.as_ref() {
        Some(RingGenerationOutcome::Generated { profile, .. }) => {
            profile.outer_radius_m / body.radius_m * f64::from(display_radius)
        }
        Some(RingGenerationOutcome::NoOccurrence { .. })
        | Some(RingGenerationOutcome::NoStableRegion { .. })
        | None => 0.0,
    };
    display_radius.max(ring_outer as f32)
}

fn mapped_orbit_band(
    display_scale: &DisplayScale,
    body: &BodyRecord,
    link: &PresentationBody,
    semi_major_axis_m: f64,
    eccentricity: f64,
) -> (f32, f32) {
    let mapping_kind = if body.kind == BodyKind::Star {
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
