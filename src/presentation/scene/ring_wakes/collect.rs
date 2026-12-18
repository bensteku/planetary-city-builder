use super::super::state::{PresentationBody, PresentationRing};
use crate::universe::BodyKind;

/// Cache every minor moon orbiting each ring host. The camera-local shader budget is selected
/// independently at runtime, so system complexity does not limit candidate discovery.
pub(in crate::presentation) fn collect_wake_candidates(
    rings: &mut [PresentationRing],
    presentation_bodies: &[PresentationBody],
) {
    for ring in rings {
        ring.wake_body_indices.clear();
        ring.wake_body_indices.extend(
            presentation_bodies
                .iter()
                .enumerate()
                .filter(|(_, candidate)| {
                    candidate.parent_index == Some(ring.body_index)
                        && candidate.kind == BodyKind::MinorMoon
                })
                .map(|(index, _)| index),
        );
        ring.telemetry
            .moon_wakes
            .reserve(ring.wake_body_indices.len());
    }
}
