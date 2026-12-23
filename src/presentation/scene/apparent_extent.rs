use super::geometry::MinorBodyInteractionEnvelope;
use crate::universe::{BodyRecord, RingGenerationOutcome};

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

pub(super) fn body_visual_extent(
    body: &BodyRecord,
    display_radius: f32,
    minor_body_envelope: Option<MinorBodyInteractionEnvelope>,
) -> f32 {
    let shape_extent = minor_body_envelope.map_or(0.0, |envelope| {
        display_radius * envelope.equatorial_semiaxis.max(envelope.polar_semiaxis)
    });
    rendered_body_extent(body, display_radius).max(shape_extent)
}
