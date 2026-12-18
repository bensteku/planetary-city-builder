use super::state::PresentationState;
use crate::universe::{BodyRecord, RingGenerationOutcome};
use bevy::prelude::Query;

/// Maximum displayed radius of a body's visible surface and any generated ring.
pub(super) fn rendered_body_extent(body: &BodyRecord, display_radius: f32) -> f32 {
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

/// Bound the visible radius of a body together with every dependent body's orbit and body.
/// `orbit_bounds` are cumulative from the root, so subtracting the host's bound leaves each
/// descendant's conservative extent around that host.
pub(super) fn apparent_system_extent(
    body_index: usize,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    let Some(body_link) = presentation.bodies.get(body_index) else {
        return 0.0;
    };
    let Ok(body) = body_records.get(body_link.domain_entity) else {
        return body_link.presentation_radius;
    };
    let display_radius = presentation
        .display_radii
        .get(body_index)
        .copied()
        .unwrap_or(body_link.presentation_radius);
    let mut extent = rendered_body_extent(body, display_radius);
    let Some(host_bound) = presentation.orbit_bounds.get(body_index).copied() else {
        return extent;
    };
    if !host_bound.is_finite() {
        return extent;
    }

    for (descendant_index, _) in presentation.bodies.iter().enumerate() {
        if descendant_index == body_index
            || !has_ancestor(presentation, descendant_index, body_index)
        {
            continue;
        }
        let Some(descendant_bound) = presentation.orbit_bounds.get(descendant_index).copied()
        else {
            continue;
        };
        if descendant_bound.is_finite() {
            extent = extent.max((descendant_bound - host_bound).max(0.0));
        }
    }
    extent
}

fn has_ancestor(
    presentation: &PresentationState,
    body_index: usize,
    ancestor_index: usize,
) -> bool {
    let mut parent_index = presentation
        .bodies
        .get(body_index)
        .and_then(|body| body.parent_index);
    for _ in 0..presentation.bodies.len() {
        let Some(current_index) = parent_index else {
            return false;
        };
        if current_index == ancestor_index {
            return true;
        }
        parent_index = presentation
            .bodies
            .get(current_index)
            .and_then(|body| body.parent_index);
    }
    false
}
