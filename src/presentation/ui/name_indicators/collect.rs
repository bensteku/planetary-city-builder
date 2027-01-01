use bevy::prelude::*;

use super::{BOTTOM_BAR_HEIGHT, IndicatorCandidate, IndicatorSubject};
use crate::{
    presentation::scene::{PresentationState, SystemMarker},
    universe::{BodyId, BodyRecord, GlobalUniverse, SystemId},
};

#[derive(Clone, Copy)]
pub(super) struct MarkerSample {
    system_id: SystemId,
    position: Vec3,
    radius: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_body_candidates(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_size: Vec2,
    selected_body: Option<BodyId>,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    body_proxies: &Query<(&GlobalTransform, &Visibility)>,
    candidates: &mut Vec<IndicatorCandidate>,
) {
    for body in &presentation.bodies {
        let Ok((proxy_transform, visibility)) = body_proxies.get(body.proxy_entity) else {
            continue;
        };
        if *visibility == Visibility::Hidden {
            continue;
        }
        let Ok(record) = body_records.get(body.domain_entity) else {
            continue;
        };
        let center = proxy_transform.translation();
        let Some(anchor) = camera.world_to_viewport(camera_transform, center).ok() else {
            continue;
        };
        if !inside_viewport(anchor, viewport_size) {
            continue;
        }
        let radius = proxy_transform.scale().max_element().abs();
        let projected_diameter_px = projected_diameter(camera, camera_transform, center, radius);
        candidates.push(IndicatorCandidate {
            subject: IndicatorSubject::Body(record.id),
            anchor,
            projected_diameter_px,
            name_length: record.name.chars().count(),
            active: selected_body == Some(record.id),
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_system_candidates(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport_size: Vec2,
    selected_system: Option<SystemId>,
    system_markers: &Query<(&SystemMarker, &GlobalTransform, &Visibility)>,
    global_universe: Option<&GlobalUniverse>,
    marker_samples: &mut Vec<MarkerSample>,
    candidates: &mut Vec<IndicatorCandidate>,
) {
    let Some(global_universe) = global_universe else {
        return;
    };
    for (marker, transform, visibility) in system_markers {
        if *visibility != Visibility::Visible {
            continue;
        }
        marker_samples.push(MarkerSample {
            system_id: marker.system_id,
            position: transform.translation(),
            radius: transform.scale().max_element().abs(),
        });
    }
    marker_samples.sort_unstable_by_key(|sample| sample.system_id);

    let mut start = 0;
    while start < marker_samples.len() {
        let system_id = marker_samples[start].system_id;
        let mut end = start + 1;
        while end < marker_samples.len() && marker_samples[end].system_id == system_id {
            end += 1;
        }
        let samples = &marker_samples[start..end];
        let center =
            samples.iter().map(|sample| sample.position).sum::<Vec3>() / samples.len() as f32;
        let radius = samples
            .iter()
            .map(|sample| sample.radius)
            .fold(0.0_f32, f32::max);
        if let Some(record) = global_universe.system(system_id)
            && let Ok(anchor) = camera.world_to_viewport(camera_transform, center)
            && inside_viewport(anchor, viewport_size)
        {
            candidates.push(IndicatorCandidate {
                subject: IndicatorSubject::System(system_id),
                anchor,
                projected_diameter_px: projected_diameter(camera, camera_transform, center, radius),
                name_length: record.system().name.chars().count(),
                active: selected_system == Some(system_id),
            });
        }
        start = end;
    }
}

fn projected_diameter(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    center: Vec3,
    radius: f32,
) -> f32 {
    if radius <= f32::EPSILON || !radius.is_finite() {
        return 0.0;
    }
    camera
        .world_to_viewport(camera_transform, center + camera_transform.up() * radius)
        .ok()
        .map_or(0.0, |edge| {
            camera
                .world_to_viewport(camera_transform, center)
                .ok()
                .map_or(0.0, |center| center.distance(edge) * 2.0)
        })
}

pub(super) fn inside_viewport(position: Vec2, viewport_size: Vec2) -> bool {
    position.is_finite()
        && position.x >= 0.0
        && position.y >= 0.0
        && position.x < viewport_size.x
        && position.y < viewport_size.y - BOTTOM_BAR_HEIGHT
}
