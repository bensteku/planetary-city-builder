use super::{
    adaptive_layout::adaptive_focus_context_spacing_target, body_positions::update_body_positions,
    frame_positions::update_frame_positions, state::PresentationState,
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{
    BodyKind, BodyRecord, OrbitalFrameRecord, RingGenerationOutcome, SandboxClock,
};
use bevy::prelude::*;

pub(super) fn update_scene_positions(
    time: Res<Time<Real>>,
    clock: Res<SandboxClock>,
    mut display_scale: ResMut<DisplayScale>,
    mut navigation: ResMut<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    frame_records: Query<&OrbitalFrameRecord>,
) {
    let target_spacing_scale = if display_scale.mode() == ScaleMode::Adaptive
        && navigation.minor_closeup_restore_scale().is_none()
    {
        adaptive_focus_context_spacing_target(
            &display_scale,
            &navigation,
            &presentation,
            &body_records,
        )
    } else {
        1.0
    };
    display_scale.advance_adaptive_context_spacing_scale(time.delta_secs(), target_spacing_scale);
    let context_spacing_scale = display_scale.adaptive_context_spacing_scale();

    presentation.display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.frame_display_positions.clear();
    presentation.frame_physical_positions_m.clear();
    presentation.frame_orbit_bounds.clear();
    presentation.system_pan_radius = 0.0;

    if navigation.mode == NavigationMode::Overview
        && let Some(restore_scale) = navigation.take_minor_closeup_restore_scale()
    {
        display_scale.set_mode(restore_scale);
    }

    update_frame_positions(
        &clock,
        &display_scale,
        context_spacing_scale,
        &mut presentation,
        &frame_records,
    );
    update_body_positions(
        &clock,
        &display_scale,
        context_spacing_scale,
        &navigation,
        &mut presentation,
        &body_records,
        &frame_records,
    );
    apply_minor_body_local_view(
        &display_scale,
        &mut navigation,
        &mut presentation,
        &body_records,
    );
}

fn apply_minor_body_local_view(
    display_scale: &DisplayScale,
    navigation: &mut NavigationState,
    presentation: &mut PresentationState,
    body_records: &Query<&BodyRecord>,
) {
    let focused_minor_id = (navigation.mode == NavigationMode::Focused)
        .then_some(navigation.selected_body)
        .flatten()
        .filter(|body_id| {
            presentation
                .bodies
                .iter()
                .find(|body| body.body_id == *body_id)
                .is_some_and(|body| body.kind == BodyKind::MinorMoon)
        });
    let Some(body_id) = focused_minor_id else {
        presentation.minor_body_local_view = None;
        return;
    };
    let Some(body_index) = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)
    else {
        presentation.minor_body_local_view = None;
        return;
    };
    let body_link = &presentation.bodies[body_index];
    let Ok(body) = body_records.get(body_link.domain_entity) else {
        presentation.minor_body_local_view = None;
        return;
    };
    let Some(host_id) = body.parent else {
        presentation.minor_body_local_view = None;
        return;
    };
    let Some(origin_physical_m) = presentation.physical_positions_m.get(body_index).copied() else {
        presentation.minor_body_local_view = None;
        return;
    };
    let origin_display = presentation.display_positions[body_index];
    if navigation.minor_local_origin_display().is_none() {
        navigation.enter_minor_local_frame(origin_display);
    } else {
        navigation.update_minor_local_origin_display(origin_display);
    }

    presentation.minor_body_local_view = Some(super::state::MinorBodyLocalView {
        body_id,
        host_id,
        origin_physical_m,
    });
    let physical_scale_active = display_scale.blend() >= 1.0;
    for index in 0..presentation.bodies.len() {
        let body_link = &presentation.bodies[index];
        let Some(physical_position_m) = presentation.physical_positions_m.get(index).copied()
        else {
            continue;
        };
        let mapped_relative = presentation.display_positions[index] - origin_display;
        let mut physical_relative = ((physical_position_m - origin_physical_m)
            / DisplayScale::METERS_PER_DISPLAY_UNIT)
            .as_vec3();
        if body_link.kind == BodyKind::MinorMoon
            && let Some(parent_index) = body_link.parent_index
            && let Some(parent_position_m) =
                presentation.physical_positions_m.get(parent_index).copied()
            && let Ok(host) = body_records.get(presentation.bodies[parent_index].domain_entity)
            && matches!(
                host.ring_generation.as_ref(),
                Some(RingGenerationOutcome::Generated { .. })
            )
        {
            let host_relative = ((parent_position_m - origin_physical_m)
                / DisplayScale::METERS_PER_DISPLAY_UNIT)
                .as_vec3();
            let moon_from_host = ((physical_position_m - parent_position_m)
                / DisplayScale::METERS_PER_DISPLAY_UNIT)
                .as_vec3();
            physical_relative =
                host_relative + moon_from_host * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER as f32;
        }
        presentation.display_positions[index] = if physical_scale_active {
            physical_relative
        } else {
            mapped_relative
        };
    }
    for (index, position) in presentation.frame_display_positions.iter_mut().enumerate() {
        if let Some(physical_position_m) = presentation.frame_physical_positions_m.get(index) {
            let mapped_relative = *position - origin_display;
            let physical_relative = ((*physical_position_m - origin_physical_m)
                / DisplayScale::METERS_PER_DISPLAY_UNIT)
                .as_vec3();
            *position = if physical_scale_active {
                physical_relative
            } else {
                mapped_relative
            };
        }
    }
    presentation.system_pan_radius = presentation
        .display_positions
        .iter()
        .zip(&presentation.display_radii)
        .map(|(position, radius)| position.length() + radius)
        .fold(0.0, f32::max);
}
