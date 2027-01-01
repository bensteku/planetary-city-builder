use super::{
    apparent_extent::body_visual_extent,
    ring_aware_orbits::{map_moon_orbit_offset, moon_orbit_mapping},
    state::{LayoutChild, LayoutNode, PresentationState},
};
use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{BodyKind, BodyRecord, OrbitalFrameRecord, OrbitalPosition};
use bevy::math::Vec3;
use bevy::prelude::Query;

const PRESENTATION_CLEARANCE_GAP_FRACTION: f32 = 0.12;
const PRESENTATION_CLEARANCE_MIN_GAP: f32 = 0.08;

/// Compute display-only lane expansions from current mapped radii and orbital envelopes.
/// The physical orbital records remain unchanged; parent and sibling order is preserved.
pub(super) fn update_orbit_clearance_scales(
    display_scale: &DisplayScale,
    presentation: &mut PresentationState,
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
) {
    let cache_key = orbit_clearance_layout_key(display_scale);
    if presentation.orbit_clearance_layout_key == Some(cache_key) {
        return;
    }

    let mut layout_children = take_layout_children_scratch(presentation);
    presentation
        .body_layout_extents
        .resize(presentation.bodies.len(), 0.0);
    presentation
        .frame_layout_extents
        .resize(presentation.frames.len(), 0.0);
    presentation.body_layout_extents.fill(0.0);
    presentation.frame_layout_extents.fill(0.0);
    for body in &mut presentation.bodies {
        body.orbit_clearance_scale = 1.0;
    }
    for frame in &mut presentation.frames {
        frame.orbit_clearance_scale = 1.0;
    }
    let presentation_weight = display_scale.mode_weight(ScaleMode::Presentation);
    if presentation_weight <= 0.0 {
        presentation.layout_children = layout_children;
        presentation.orbit_clearance_layout_key = Some(cache_key);
        return;
    }

    for (child_index, child_link) in presentation.bodies.iter().enumerate() {
        let parent = child_link
            .parent_index
            .map(LayoutNode::Body)
            .or_else(|| child_link.parent_frame_index.map(LayoutNode::Frame));
        let Some(parent) = parent else {
            continue;
        };
        let Ok(child_body) = body_records.get(child_link.domain_entity) else {
            continue;
        };
        let Some(orbit) = child_body.orbit else {
            continue;
        };
        layout_children.push(LayoutChild {
            parent,
            node: LayoutNode::Body(child_index),
            semi_major_axis_m: orbit.semi_major_axis_m,
        });
    }
    for (child_index, child_link) in presentation.frames.iter().enumerate() {
        let Some(parent) = child_link.parent_frame_index.map(LayoutNode::Frame) else {
            continue;
        };
        let Ok(child_frame) = frame_records.get(child_link.domain_entity) else {
            continue;
        };
        let Some(orbit) = child_frame.orbit else {
            continue;
        };
        layout_children.push(LayoutChild {
            parent,
            node: LayoutNode::Frame(child_index),
            semi_major_axis_m: orbit.semi_major_axis_m,
        });
    }
    layout_children.sort_unstable_by(|first, second| {
        first
            .parent
            .cmp(&second.parent)
            .then_with(|| first.semi_major_axis_m.total_cmp(&second.semi_major_axis_m))
            .then_with(|| first.node.cmp(&second.node))
    });

    for parent_index in (0..presentation.bodies.len()).rev() {
        let body_link = &presentation.bodies[parent_index];
        let Ok(parent_body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let parent_extent = body_visual_extent(
            parent_body,
            display_scale.map_body_radius_blended(
                parent_body.radius_m,
                parent_body.kind,
                display_scale.blend(),
            ),
            body_link.interaction_envelope,
        );
        let children = child_range(&layout_children, LayoutNode::Body(parent_index));
        let subtree_extent = assign_lane_clearances(
            display_scale,
            presentation,
            children,
            parent_extent,
            body_records,
            frame_records,
            None,
        );
        presentation.body_layout_extents[parent_index] = subtree_extent;
    }

    for parent_index in (0..presentation.frames.len()).rev() {
        let parent_frame = &presentation.frames[parent_index];
        let Ok(parent_record) = frame_records.get(parent_frame.domain_entity) else {
            continue;
        };
        let children = child_range(&layout_children, LayoutNode::Frame(parent_index));

        let pair_components = if parent_record.relative_orbit.is_some() {
            let mut candidates = [None, None];
            let mut component_count = 0;
            for child in children.iter().copied() {
                let is_stellar_component = match child.node {
                    LayoutNode::Body(index) => presentation
                        .bodies
                        .get(index)
                        .is_some_and(|body| body.kind.is_system_center()),
                    LayoutNode::Frame(_) => true,
                };
                if is_stellar_component {
                    if component_count < candidates.len() {
                        candidates[component_count] = Some(child);
                    }
                    component_count += 1;
                }
            }
            (component_count == 2).then_some(candidates)
        } else {
            None
        };
        let subtree_extent = if let Some([Some(first), Some(second)]) = pair_components {
            let pair_extent = assign_paired_frame_clearance(
                display_scale,
                presentation,
                children,
                body_records,
                frame_records,
            );
            if let Some(pair_extent) = pair_extent {
                assign_lane_clearances(
                    display_scale,
                    presentation,
                    children,
                    pair_extent,
                    body_records,
                    frame_records,
                    Some([first.node, second.node]),
                )
                .max(pair_extent)
            } else {
                assign_lane_clearances(
                    display_scale,
                    presentation,
                    children,
                    0.0,
                    body_records,
                    frame_records,
                    None,
                )
            }
        } else {
            assign_lane_clearances(
                display_scale,
                presentation,
                children,
                0.0,
                body_records,
                frame_records,
                None,
            )
        };
        presentation.frame_layout_extents[parent_index] = subtree_extent;
    }
    for body in &mut presentation.bodies {
        body.orbit_clearance_scale = 1.0 + (body.orbit_clearance_scale - 1.0) * presentation_weight;
    }
    for frame in &mut presentation.frames {
        frame.orbit_clearance_scale =
            1.0 + (frame.orbit_clearance_scale - 1.0) * presentation_weight;
    }
    presentation.layout_children = layout_children;
    presentation.orbit_clearance_layout_key = Some(cache_key);
}

fn take_layout_children_scratch(presentation: &mut PresentationState) -> Vec<LayoutChild> {
    let mut children = std::mem::take(&mut presentation.layout_children);
    // Reuse the scratch allocation without retaining edges from the previous rebuild.
    children.clear();
    children
}

fn orbit_clearance_layout_key(display_scale: &DisplayScale) -> (ScaleMode, u32) {
    (
        display_scale.mode(),
        display_scale.mode_weight(ScaleMode::Presentation).to_bits(),
    )
}

fn assign_lane_clearances(
    display_scale: &DisplayScale,
    presentation: &mut PresentationState,
    children: &[LayoutChild],
    parent_extent: f32,
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
    skip: Option<[LayoutNode; 2]>,
) -> f32 {
    let mut outer_edge = parent_extent;
    let mut previous_extent = parent_extent;
    for child in children.iter().copied() {
        if skip.is_some_and(|nodes| nodes.contains(&child.node)) {
            continue;
        }
        let Some((periapsis, apoapsis)) = mapped_orbit_band(
            display_scale,
            presentation,
            child.node,
            body_records,
            frame_records,
        ) else {
            continue;
        };
        let child_extent = subtree_extent(presentation, child.node);
        let scale = if is_minor_moon(presentation, child.node) {
            // Minor moons retain their host-local orbit positions. Their compressed radius keeps
            // them within those lanes; the population is not spread apart as a presentation cue.
            1.0
        } else {
            required_lane_scale(outer_edge, previous_extent, child_extent, periapsis)
        };
        set_clearance_scale(presentation, child.node, scale);
        outer_edge = outer_edge.max(scale * apoapsis + child_extent);
        previous_extent = child_extent;
    }
    outer_edge
}

fn assign_paired_frame_clearance(
    display_scale: &DisplayScale,
    presentation: &mut PresentationState,
    children: &[LayoutChild],
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
) -> Option<f32> {
    let mut components = children.iter().filter(|child| match child.node {
        LayoutNode::Body(index) => presentation
            .bodies
            .get(index)
            .is_some_and(|body| body.kind.is_system_center()),
        LayoutNode::Frame(_) => true,
    });
    let first = components.next()?.node;
    let second = components.next()?.node;
    let first_band = mapped_orbit_band(
        display_scale,
        presentation,
        first,
        body_records,
        frame_records,
    )?;
    let second_band = mapped_orbit_band(
        display_scale,
        presentation,
        second,
        body_records,
        frame_records,
    )?;
    let first_extent = subtree_extent(presentation, first);
    let second_extent = subtree_extent(presentation, second);
    let separation_at_periapsis = first_band.0 + second_band.0;
    let scale = required_lane_scale(
        first_extent,
        first_extent,
        second_extent,
        separation_at_periapsis,
    );
    set_clearance_scale(presentation, first, scale);
    set_clearance_scale(presentation, second, scale);
    Some((scale * first_band.1 + first_extent).max(scale * second_band.1 + second_extent))
}

fn child_range(children: &[LayoutChild], parent: LayoutNode) -> &[LayoutChild] {
    let start = children.partition_point(|child| child.parent < parent);
    let end = children.partition_point(|child| child.parent <= parent);
    &children[start..end]
}

fn required_lane_scale(
    previous_outer_edge: f32,
    previous_extent: f32,
    child_extent: f32,
    child_periapsis: f32,
) -> f32 {
    if !previous_outer_edge.is_finite()
        || !previous_extent.is_finite()
        || !child_extent.is_finite()
        || !child_periapsis.is_finite()
        || child_periapsis <= f32::EPSILON
    {
        return 1.0;
    }
    let combined_extent = previous_extent.max(0.0) + child_extent.max(0.0);
    let clearance_gap =
        (combined_extent * PRESENTATION_CLEARANCE_GAP_FRACTION).max(PRESENTATION_CLEARANCE_MIN_GAP);
    let required_periapsis = previous_outer_edge + clearance_gap + child_extent.max(0.0);
    (required_periapsis / child_periapsis).max(1.0)
}

fn mapped_orbit_band(
    display_scale: &DisplayScale,
    presentation: &PresentationState,
    child: LayoutNode,
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
) -> Option<(f32, f32)> {
    let orbit = match child {
        LayoutNode::Body(index) => {
            body_records
                .get(presentation.bodies.get(index)?.domain_entity)
                .ok()?
                .orbit?
        }
        LayoutNode::Frame(index) => {
            frame_records
                .get(presentation.frames.get(index)?.domain_entity)
                .ok()?
                .orbit?
        }
    };
    let periapsis = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
    let apoapsis = orbit.semi_major_axis_m * (1.0 + orbit.eccentricity);
    let map_radius = |distance_m| {
        let offset = OrbitalPosition {
            x_m: distance_m,
            y_m: 0.0,
            z_m: 0.0,
        };
        mapped_orbit_offset(display_scale, presentation, child, offset, body_records).length()
    };
    Some((map_radius(periapsis), map_radius(apoapsis)))
}

fn mapped_orbit_offset(
    display_scale: &DisplayScale,
    presentation: &PresentationState,
    child: LayoutNode,
    offset: OrbitalPosition,
    body_records: &Query<&BodyRecord>,
) -> Vec3 {
    let blend = display_scale.blend();
    match child {
        LayoutNode::Frame(_) => {
            display_scale.map_orbital_offset_blended(offset, BodyKind::RockyPlanet, 0.0, 0.0, blend)
        }
        LayoutNode::Body(index) => {
            let Some(link) = presentation.bodies.get(index) else {
                return Vec3::ZERO;
            };
            let Ok(body) = body_records.get(link.domain_entity) else {
                return Vec3::ZERO;
            };
            if let Some(parent_index) = link.parent_index
                && let Some(parent_link) = presentation.bodies.get(parent_index)
                && let Ok(parent) = body_records.get(parent_link.domain_entity)
                && matches!(
                    body.kind,
                    BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
                )
            {
                let parent_display_radius =
                    display_scale.map_body_radius_blended(parent.radius_m, parent.kind, blend);
                let body_display_radius =
                    display_scale.map_body_radius_blended(body.radius_m, body.kind, blend);
                let mapping = moon_orbit_mapping(
                    display_scale,
                    body,
                    parent,
                    parent_display_radius,
                    parent_display_radius,
                    body_display_radius,
                    blend,
                );
                return map_moon_orbit_offset(
                    display_scale,
                    offset,
                    body,
                    parent,
                    body_display_radius,
                    blend,
                    mapping,
                );
            }
            let mapping_kind = if body.kind.is_system_center() {
                BodyKind::RockyPlanet
            } else {
                body.kind
            };
            display_scale.map_orbital_offset_blended(
                offset,
                mapping_kind,
                0.0,
                display_scale.map_body_radius_blended(body.radius_m, body.kind, blend),
                blend,
            )
        }
    }
}

fn subtree_extent(presentation: &PresentationState, child: LayoutNode) -> f32 {
    match child {
        LayoutNode::Body(index) => presentation
            .body_layout_extents
            .get(index)
            .copied()
            .unwrap_or(0.0),
        LayoutNode::Frame(index) => presentation
            .frame_layout_extents
            .get(index)
            .copied()
            .unwrap_or(0.0),
    }
}

fn is_minor_moon(presentation: &PresentationState, child: LayoutNode) -> bool {
    matches!(child, LayoutNode::Body(index) if presentation.bodies.get(index).is_some_and(|body| body.kind == BodyKind::MinorMoon))
}

fn set_clearance_scale(presentation: &mut PresentationState, child: LayoutNode, scale: f32) {
    if !scale.is_finite() || scale < 1.0 {
        return;
    }
    match child {
        LayoutNode::Body(index) => {
            if let Some(body) = presentation.bodies.get_mut(index) {
                body.orbit_clearance_scale = scale;
            }
        }
        LayoutNode::Frame(index) => {
            if let Some(frame) = presentation.frames.get_mut(index) {
                frame.orbit_clearance_scale = scale;
            }
        }
    }
}

#[cfg(test)]
mod tests;
