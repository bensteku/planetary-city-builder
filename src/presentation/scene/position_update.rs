use super::{
    adaptive_layout::adaptive_focus_context_spacing_target, body_positions::update_body_positions,
    frame_positions::update_frame_positions, state::PresentationState,
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord, OrbitalFrameRecord, SandboxClock};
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
    let target_spacing_scale = if display_scale.mode() == ScaleMode::Adaptive {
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
    apply_minor_body_local_view(&mut navigation, &mut presentation, &body_records);
}

fn apply_minor_body_local_view(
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
    for (index, body_link) in presentation.bodies.iter_mut().enumerate() {
        body_link.presentation_orbit_scale_factor = 1.0;
        let Some(physical_position_m) = presentation.physical_positions_m.get(index).copied()
        else {
            continue;
        };
        presentation.display_positions[index] = ((physical_position_m - origin_physical_m)
            / DisplayScale::METERS_PER_DISPLAY_UNIT)
            .as_vec3();
        if let Ok(record) = body_records.get(body_link.domain_entity) {
            let radius = (record.radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT
                * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER) as f32;
            presentation.display_radii[index] = radius;
            body_link.presentation_radius = radius;
        }
    }
    for (index, position) in presentation.frame_display_positions.iter_mut().enumerate() {
        if let Some(physical_position_m) = presentation.frame_physical_positions_m.get(index) {
            *position = ((*physical_position_m - origin_physical_m)
                / DisplayScale::METERS_PER_DISPLAY_UNIT)
                .as_vec3();
        }
    }
    presentation.system_pan_radius = presentation
        .display_positions
        .iter()
        .zip(&presentation.display_radii)
        .map(|(position, radius)| position.length() + radius)
        .fold(0.0, f32::max);
}
