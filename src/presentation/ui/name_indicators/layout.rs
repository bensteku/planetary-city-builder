use std::collections::HashMap;

use bevy::prelude::*;

use super::{IndicatorSubject, NameIndicatorState};
use crate::presentation::{
    navigation::NavigationState,
    scene::{InterstellarViewState, PresentationState, SystemMarker},
    ui::theme::body_kind_color,
};
use crate::universe::{BodyKind, BodyRecord, GlobalUniverse, SystemId};

const SHOW_DIAMETER_THRESHOLD_PX: f32 = 11.0;
const HIDE_DIAMETER_THRESHOLD_PX: f32 = 7.0;
const INTERSTELLAR_SHOW_DIAMETER_PX: f32 = 5.5;
const INTERSTELLAR_HIDE_DIAMETER_PX: f32 = 3.5;
const INDICATOR_HEIGHT_PX: f32 = 22.0;
const INDICATOR_MIN_WIDTH_PX: f32 = 78.0;
const INDICATOR_MAX_WIDTH_PX: f32 = 216.0;
const INDICATOR_CHAR_WIDTH_PX: f32 = 7.0;
const INDICATOR_HORIZONTAL_PADDING_PX: f32 = 26.0;
const INDICATOR_CLEARANCE_PX: f32 = 8.0;
const INDICATOR_OVERLAP_GAP_PX: f32 = 5.0;

pub(super) struct IndicatorCandidate {
    pub(super) subject: IndicatorSubject,
    pub(super) label: String,
    pub(super) dot_color: Color,
    pub(super) anchor_px: Vec2,
    pub(super) projected_radius_px: f32,
    pub(super) selected: bool,
    pub(super) priority_score: f32,
}

pub(super) fn estimate_plate_size(label: &str) -> Vec2 {
    let estimated_width = (label.chars().count() as f32 * INDICATOR_CHAR_WIDTH_PX
        + INDICATOR_HORIZONTAL_PADDING_PX)
        .clamp(INDICATOR_MIN_WIDTH_PX, INDICATOR_MAX_WIDTH_PX);
    Vec2::new(estimated_width, INDICATOR_HEIGHT_PX)
}

pub(super) fn place_non_overlapping(
    anchor: Vec2,
    projected_radius_px: f32,
    size: Vec2,
    safe_min: Vec2,
    safe_max: Vec2,
    placed: &[Rect],
) -> Option<Rect> {
    let offset = projected_radius_px.clamp(6.0, 56.0) + INDICATOR_CLEARANCE_PX;
    let candidate_origins = [
        Vec2::new(anchor.x - size.x * 0.5, anchor.y - offset - size.y),
        Vec2::new(anchor.x + offset, anchor.y - size.y * 0.5),
        Vec2::new(anchor.x - offset - size.x, anchor.y - size.y * 0.5),
        Vec2::new(anchor.x - size.x * 0.5, anchor.y + offset),
    ];

    for origin in candidate_origins {
        let clamped_min = Vec2::new(
            origin
                .x
                .clamp(safe_min.x, (safe_max.x - size.x).max(safe_min.x)),
            origin
                .y
                .clamp(safe_min.y, (safe_max.y - size.y).max(safe_min.y)),
        );
        let candidate_rect = Rect::from_corners(clamped_min, clamped_min + size);
        let padded = Rect::from_corners(
            candidate_rect.min - Vec2::splat(INDICATOR_OVERLAP_GAP_PX),
            candidate_rect.max + Vec2::splat(INDICATOR_OVERLAP_GAP_PX),
        );
        if !placed
            .iter()
            .any(|existing| !existing.intersect(padded).is_empty())
        {
            return Some(candidate_rect);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_interstellar_candidates(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    projection: &Projection,
    viewport: Vec2,
    view_state: &InterstellarViewState,
    global_universe: Option<&GlobalUniverse>,
    markers: &Query<(&SystemMarker, &GlobalTransform)>,
    state: &NameIndicatorState,
) -> Vec<IndicatorCandidate> {
    let Some(universe) = global_universe else {
        return Vec::new();
    };
    let focal_scale = match projection {
        Projection::Perspective(perspective) => viewport.y / (2.0 * (perspective.fov * 0.5).tan()),
        _ => viewport.y,
    };
    let selected_id = view_state
        .system_lock()
        .map(|lock| lock.system_id)
        .or_else(|| view_state.selected_system_id());

    let mut seen_systems: HashMap<SystemId, (Vec3, f32)> = HashMap::new();
    for (marker, transform) in markers.iter() {
        let position = transform.translation();
        let entry = seen_systems
            .entry(marker.system_id)
            .or_insert((position, 0.0));
        entry.1 = entry.1.max(transform.scale().max_element().max(0.25));
    }

    let mut candidates = Vec::new();
    for (system_id, (world_position, approx_radius)) in seen_systems {
        let Ok(screen_pos) = camera.world_to_viewport(camera_transform, world_position) else {
            continue;
        };
        if screen_pos.x < 0.0
            || screen_pos.x > viewport.x
            || screen_pos.y < 0.0
            || screen_pos.y > viewport.y
        {
            continue;
        }
        let distance = (world_position - camera_transform.translation())
            .length()
            .max(0.01);
        let projected_diameter_px = (2.0 * approx_radius / distance) * focal_scale;
        let subject = IndicatorSubject::System(system_id);
        let selected = selected_id == Some(system_id);
        let was_visible = state.contains(subject);
        let threshold = if was_visible {
            INTERSTELLAR_HIDE_DIAMETER_PX
        } else {
            INTERSTELLAR_SHOW_DIAMETER_PX
        };
        if !selected && projected_diameter_px < threshold {
            continue;
        }
        let (label, primary_kind) = universe.system(system_id).map_or_else(
            || (system_id.to_string(), BodyKind::Star),
            |record| {
                let kind = record
                    .system()
                    .bodies
                    .iter()
                    .find(|b| b.kind.is_system_center())
                    .map_or(BodyKind::Star, |b| b.kind);
                (record.system().name.clone(), kind)
            },
        );
        candidates.push(IndicatorCandidate {
            subject,
            label,
            dot_color: body_kind_color(primary_kind),
            anchor_px: screen_pos,
            projected_radius_px: projected_diameter_px * 0.5,
            selected,
            priority_score: projected_diameter_px,
        });
    }
    candidates
}

pub(super) fn collect_system_candidates(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    viewport: Vec2,
    navigation: &NavigationState,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    state: &NameIndicatorState,
) -> Vec<IndicatorCandidate> {
    let mut candidates = Vec::new();
    for (index, body) in presentation.bodies.iter().enumerate() {
        let Some(&local_pos) = presentation.display_positions.get(index) else {
            continue;
        };
        let Ok(screen_pos) = camera.world_to_viewport(camera_transform, local_pos) else {
            continue;
        };
        if screen_pos.x < 0.0
            || screen_pos.x > viewport.x
            || screen_pos.y < 0.0
            || screen_pos.y > viewport.y
        {
            continue;
        }
        let subject = IndicatorSubject::Body(body.body_id);
        let selected = navigation.selected_body == Some(body.body_id);
        let was_visible = state.contains(subject);
        let threshold = if was_visible {
            HIDE_DIAMETER_THRESHOLD_PX
        } else {
            SHOW_DIAMETER_THRESHOLD_PX
        };
        if !selected && body.projected_diameter_px < threshold {
            continue;
        }
        let label = body_records
            .get(body.domain_entity)
            .map_or_else(|_| body.body_id.to_string(), |record| record.name.clone());
        candidates.push(IndicatorCandidate {
            subject,
            label,
            dot_color: body_kind_color(body.kind),
            anchor_px: screen_pos,
            projected_radius_px: body.projected_diameter_px * 0.5,
            selected,
            priority_score: body.projected_diameter_px,
        });
    }
    candidates
}
