use bevy::prelude::*;

use super::marker_catalog::SystemMarker;
use crate::universe::{BodyId, SystemId};

#[cfg(test)]
mod tests;

/// Minimum selectable marker radius in logical viewport pixels.
const MIN_MARKER_PICK_RADIUS_LOGICAL_PIXELS: f32 = 8.0;

/// Pick only generated-system marker proxies. Ties resolve by stable system ID, then body ID.
pub(in crate::presentation) fn pick_system_marker<'a>(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    cursor_position: Vec2,
    markers: impl IntoIterator<Item = (&'a SystemMarker, &'a GlobalTransform)>,
) -> Option<SystemId> {
    let candidates = markers
        .into_iter()
        .filter_map(|(marker, marker_transform)| {
            let center_world = marker_transform.translation();
            let Ok(center_viewport) = camera.world_to_viewport(camera_transform, center_world)
            else {
                return None;
            };
            let radius_world = marker_transform.scale().abs().max_element();
            let camera_right = camera_transform.rotation() * Vec3::X;
            let Ok(edge_viewport) = camera
                .world_to_viewport(camera_transform, center_world + camera_right * radius_world)
            else {
                return None;
            };
            let projected_radius = center_viewport.distance(edge_viewport);
            let pick_radius = projected_radius.max(MIN_MARKER_PICK_RADIUS_LOGICAL_PIXELS);
            let distance_squared = center_viewport.distance_squared(cursor_position);
            if distance_squared > pick_radius * pick_radius {
                return None;
            }
            Some((distance_squared, marker.system_id, marker.body_id))
        });
    resolve_marker_hit(candidates).map(|(system_id, _)| system_id)
}

fn resolve_marker_hit(
    candidates: impl IntoIterator<Item = (f32, SystemId, BodyId)>,
) -> Option<(SystemId, BodyId)> {
    candidates
        .into_iter()
        .min_by(|first, second| {
            first
                .0
                .total_cmp(&second.0)
                .then_with(|| first.1.cmp(&second.1))
                .then_with(|| first.2.cmp(&second.2))
        })
        .map(|(_, system_id, body_id)| (system_id, body_id))
}
