use super::{
    adaptive_layout::adaptive_focus_context_spacing_target,
    body_positions::update_body_positions,
    camera_aim::camera_transform,
    frame_positions::update_frame_positions,
    state::{MinorBodyLocalView, PresentationState},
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
    presentation.system_display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.frame_display_positions.clear();
    presentation.frame_system_display_positions.clear();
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
    // Keep hierarchical evaluation system-relative, then localize all render arrays together.
    apply_render_origin(
        &display_scale,
        &navigation,
        &mut presentation,
        &body_records,
    );
}

fn apply_render_origin(
    display_scale: &DisplayScale,
    navigation: &NavigationState,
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
    let minor_local_view = focused_minor_id.and_then(|body_id| {
        let body_index = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == body_id)?;
        let body_link = &presentation.bodies[body_index];
        let body = body_records.get(body_link.domain_entity).ok()?;
        let host_id = body.parent?;
        let origin_physical_m = *presentation.physical_positions_m.get(body_index)?;
        Some((body_id, host_id, body_index, origin_physical_m))
    });

    let origin_index = minor_local_view
        .map(|(_, _, body_index, _)| body_index)
        .or_else(|| {
            navigation
                .camera_aim_body_id()
                .or_else(|| navigation.transition_anchor())
                .or_else(|| navigation.focused_anchor())
                .and_then(|body_id| {
                    presentation
                        .bodies
                        .iter()
                        .position(|body| body.body_id == body_id)
                })
        });
    let physical_mapping_active = display_scale.blend() >= 1.0;
    let origin_physical_m = minor_local_view
        .map(|(_, _, _, origin_physical_m)| origin_physical_m)
        .or_else(|| {
            origin_index.and_then(|index| presentation.physical_positions_m.get(index).copied())
        })
        .unwrap_or(navigation.pose.target * DisplayScale::METERS_PER_DISPLAY_UNIT);
    let origin_display = if physical_mapping_active {
        origin_physical_m / DisplayScale::METERS_PER_DISPLAY_UNIT
    } else {
        origin_index
            .and_then(|index| presentation.system_display_positions.get(index).copied())
            .unwrap_or(navigation.pose.target)
    };
    presentation.render_frame.origin_physical_m = origin_physical_m;
    presentation.render_frame.origin_display = origin_display;
    presentation.render_frame.physical_mapping_active = physical_mapping_active;
    presentation.minor_body_local_view =
        minor_local_view.map(|(body_id, host_id, _, _)| MinorBodyLocalView { body_id, host_id });

    presentation.display_positions.clear();
    for index in 0..presentation.bodies.len() {
        let body_link = &presentation.bodies[index];
        let Some(physical_position_m) = presentation.physical_positions_m.get(index).copied()
        else {
            presentation.display_positions.push(bevy::math::Vec3::ZERO);
            continue;
        };
        let mut system_display_position = if physical_mapping_active {
            physical_position_m / DisplayScale::METERS_PER_DISPLAY_UNIT
        } else {
            presentation.system_display_positions[index]
        };
        let mut render_local_position = if physical_mapping_active {
            physical_position_to_local(physical_position_m, origin_physical_m)
        } else {
            (system_display_position - origin_display).as_vec3()
        };
        if physical_mapping_active
            && minor_local_view.is_some()
            && body_link.kind == BodyKind::MinorMoon
            && let Some(parent_index) = body_link.parent_index
            && let Some(parent_position_m) =
                presentation.physical_positions_m.get(parent_index).copied()
            && let Ok(host) = body_records.get(presentation.bodies[parent_index].domain_entity)
            && matches!(
                host.ring_generation.as_ref(),
                Some(RingGenerationOutcome::Generated { .. })
            )
        {
            let moon_from_host = physical_position_m - parent_position_m;
            // Dimensionless radius-scale multiplier is applied to the physical meter offset before unit conversion.
            system_display_position = (parent_position_m
                + moon_from_host * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER)
                / DisplayScale::METERS_PER_DISPLAY_UNIT;
            render_local_position = (system_display_position - origin_display).as_vec3();
        }
        if physical_mapping_active {
            presentation.system_display_positions[index] = system_display_position;
        }
        presentation.display_positions.push(render_local_position);
    }
    presentation.frame_display_positions.clear();
    for index in 0..presentation.frames.len() {
        if let Some(physical_position_m) = presentation.frame_physical_positions_m.get(index) {
            let system_display_position = if physical_mapping_active {
                *physical_position_m / DisplayScale::METERS_PER_DISPLAY_UNIT
            } else {
                presentation.frame_system_display_positions[index]
            };
            if physical_mapping_active {
                presentation.frame_system_display_positions[index] = system_display_position;
            }
            let render_local_position = if physical_mapping_active {
                physical_position_to_local(*physical_position_m, origin_physical_m)
            } else {
                (system_display_position - origin_display).as_vec3()
            };
            presentation
                .frame_display_positions
                .push(render_local_position);
        } else {
            presentation
                .frame_display_positions
                .push(bevy::math::Vec3::ZERO);
        }
    }
    presentation.render_frame.camera_local_transform = camera_transform(navigation, presentation);
}

fn physical_position_to_local(
    position_m: bevy::math::DVec3,
    origin_m: bevy::math::DVec3,
) -> bevy::math::Vec3 {
    ((position_m - origin_m) / DisplayScale::METERS_PER_DISPLAY_UNIT).as_vec3()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_render_coordinates_ignore_system_translation() {
        let origin = bevy::math::DVec3::new(9.0e16, -2.0e16, 5.0e15);
        let relative_position_m = bevy::math::DVec3::new(1.0e12, 2.0e11, -4.0e11);
        let system_translation = bevy::math::DVec3::new(4.0e16, -8.0e15, 2.0e15);
        let local = physical_position_to_local(origin + relative_position_m, origin);
        let translated_local = physical_position_to_local(
            origin + system_translation + relative_position_m,
            origin + system_translation,
        );

        assert!(local.abs_diff_eq(translated_local, 1.0e-5));
        assert!(local.abs_diff_eq(bevy::math::Vec3::new(100.0, 20.0, -40.0), 1.0e-5));
    }
}
