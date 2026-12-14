use super::{
    appearance::CloudWindSpeedMultiplier,
    frame_edit::apply_frame_edit,
    navigation::{
        FocusFrame, body_candidates, focus_target_for_body, navigation_anchor_position,
        retarget_focused_body_for_scale_mode, vertical_fov,
    },
    ring_motion::RingMotionClock,
    state::PresentationState,
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    actions::GameAction,
    navigation::{NavigationState, PickRay, pick_body},
};
use crate::universe::{BodyRecord, DEFAULT_SANDBOX_TIME_SCALE, OrbitalFrameRecord, SandboxClock};
use bevy::prelude::*;

pub(in crate::presentation::scene) fn is_physical_edit_action(action: GameAction) -> bool {
    matches!(
        action,
        GameAction::SetBodyMass { .. }
            | GameAction::SetBodyRadius { .. }
            | GameAction::SetStarLuminosity { .. }
            | GameAction::SetBodySpin { .. }
            | GameAction::SetBodyOrbit { .. }
            | GameAction::SetFrameOrbit { .. }
            | GameAction::SetFramePairOrbit { .. }
    )
}

fn is_frame_edit_action(action: GameAction) -> bool {
    matches!(
        action,
        GameAction::SetFrameOrbit { .. } | GameAction::SetFramePairOrbit { .. }
    )
}

pub(in crate::presentation::scene) fn apply_physical_edit(
    action: GameAction,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
) -> Result<(), String> {
    if is_frame_edit_action(action) {
        apply_frame_edit(action, body_records, frame_records, presentation)
    } else {
        super::body_edit::apply_body_edit(action, body_records, frame_records, presentation)
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::presentation::scene) fn apply_game_action(
    action: GameAction,
    navigation: &mut NavigationState,
    display_scale: &mut DisplayScale,
    clock: &mut SandboxClock,
    ring_motion_clock: &mut RingMotionClock,
    cloud_wind_speed_multiplier: &mut CloudWindSpeedMultiplier,
    ambient_light: &mut GlobalAmbientLight,
    camera: &Camera,
    projection: &Projection,
    logical_viewport: Vec2,
    physical_viewport: Vec2,
    presentation: &mut PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Result<(), String> {
    action.validate()?;
    let anchor_position = navigation_anchor_position(navigation, presentation, body_records);
    match action {
        GameAction::OrbitCamera { delta_physical_px } => navigation.orbit(
            Vec2::from_array(delta_physical_px),
            physical_viewport,
            anchor_position,
        ),
        GameAction::PanCamera { delta_physical_px } => navigation.pan(
            Vec2::from_array(delta_physical_px),
            physical_viewport.y,
            anchor_position,
            presentation.system_pan_radius,
            body_candidates(presentation),
        ),
        GameAction::ZoomCamera { wheel_steps } => {
            let centered_body = camera
                .viewport_to_world(
                    &GlobalTransform::from(navigation.pose.transform()),
                    logical_viewport * 0.5,
                )
                .ok()
                .and_then(|ray| {
                    pick_body(
                        PickRay {
                            origin: ray.origin,
                            direction: ray.direction.as_vec3(),
                        },
                        body_candidates(presentation),
                        logical_viewport.y,
                        vertical_fov(projection),
                        0.0,
                    )
                });
            let overview_minimum_distance = centered_body
                .and_then(|body_id| {
                    let body_index = presentation
                        .bodies
                        .iter()
                        .position(|body| body.body_id == body_id)?;
                    let body_link = presentation.bodies.get(body_index)?;
                    let body = body_records.get(body_link.domain_entity).ok()?;
                    let body_center = *presentation.display_positions.get(body_index)?;
                    let radius = display_scale.map_body_radius_blended(
                        body.radius_m,
                        body.kind,
                        display_scale.focus_radius_blend(),
                    );
                    let max_view_fraction =
                        display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
                    let camera_position = navigation.pose.transform().translation;
                    let view_direction =
                        (navigation.pose.target - camera_position).try_normalize()?;
                    let body_depth_from_target =
                        (body_center - navigation.pose.target).dot(view_direction);
                    let framing_distance =
                        radius / (max_view_fraction * (vertical_fov(projection) * 0.5).tan());
                    Some((framing_distance - body_depth_from_target).max(1.0e-5))
                })
                .unwrap_or(10.0);
            navigation.zoom(
                wheel_steps,
                anchor_position,
                overview_minimum_distance,
                body_candidates(presentation),
            );
        }
        GameAction::FocusBody { body_id } => {
            let target_kind = presentation
                .bodies
                .iter()
                .find(|body| body.body_id == body_id)
                .map(|body| body.kind)
                .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
            if target_kind != crate::universe::BodyKind::MinorMoon
                && let Some(previous_scale) = navigation.end_minor_body_closeup()
            {
                display_scale.set_mode(previous_scale);
            }
            let previous_scale = display_scale.mode();
            if target_kind == crate::universe::BodyKind::MinorMoon {
                display_scale.set_mode(ScaleMode::Physical);
            }
            let focus_target = focus_target_for_body(
                body_id,
                navigation.pose,
                *display_scale,
                presentation,
                body_records,
                FocusFrame {
                    elapsed_seconds: clock.elapsed_seconds(),
                    viewport_size: physical_viewport,
                    vertical_fov_rad: vertical_fov(projection),
                },
            )
            .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
            if target_kind == crate::universe::BodyKind::MinorMoon {
                navigation.begin_minor_body_focus(focus_target, previous_scale);
            } else {
                navigation.start_focus(focus_target);
            }
        }
        GameAction::ReturnToOverview => navigation.return_to_overview(),
        GameAction::ClearSelection => navigation.clear_selection(),
        GameAction::CycleScaleMode => {
            if navigation.minor_closeup_restore_scale().is_some() {
                display_scale.set_mode(navigation.minor_closeup_restore_scale().unwrap());
                let selected = display_scale.cycle_mode();
                navigation.set_minor_closeup_restore_scale(selected);
                display_scale.set_mode(ScaleMode::Physical);
                info!("scale mode after minor-body close-up: {selected:?}");
            } else {
                info!("scale mode: {:?}", display_scale.cycle_mode());
                retarget_focused_body_for_scale_mode(
                    navigation,
                    *display_scale,
                    presentation,
                    body_records,
                    FocusFrame {
                        elapsed_seconds: clock.elapsed_seconds(),
                        viewport_size: physical_viewport,
                        vertical_fov_rad: vertical_fov(projection),
                    },
                );
            }
        }
        GameAction::CycleSimulationSpeed => {
            let (label, time_scale, paused) = if clock.is_paused() || clock.time_scale() == 0.0 {
                ("real time", 1.0, false)
            } else if clock.time_scale() == 1.0 {
                ("2x real time", 2.0, false)
            } else if clock.time_scale() == 2.0 {
                ("1/32 default", DEFAULT_SANDBOX_TIME_SCALE / 32.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 32.0 {
                ("1/16 default", DEFAULT_SANDBOX_TIME_SCALE / 16.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 16.0 {
                ("1/8 default", DEFAULT_SANDBOX_TIME_SCALE / 8.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 8.0 {
                ("1/4 default", DEFAULT_SANDBOX_TIME_SCALE / 4.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 4.0 {
                ("half default", DEFAULT_SANDBOX_TIME_SCALE * 0.5, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE * 0.5 {
                ("default", DEFAULT_SANDBOX_TIME_SCALE, false)
            } else {
                ("stopped", clock.time_scale(), true)
            };
            clock
                .set_time_scale(time_scale)
                .map_err(|error| error.to_string())?;
            clock.set_paused(paused);
            info!("simulation speed: {label}");
        }
        GameAction::CycleCloudWindSpeedMultiplier => {
            let multiplier = cloud_wind_speed_multiplier.cycle(clock.elapsed_seconds())?;
            info!("gas giant cloud wind speed multiplier: {multiplier}x");
        }
        GameAction::CycleRingWakeDebugMode => {
            presentation.ring_wake_debug_mode = presentation.ring_wake_debug_mode.cycle();
            info!(
                "ring wake debug mode: {}",
                presentation.ring_wake_debug_mode.as_str()
            );
        }
        GameAction::SetRingWakeDebugMode { mode } => {
            presentation.ring_wake_debug_mode = mode;
            info!("ring wake debug mode: {}", mode.as_str());
        }
        GameAction::SetScaleMode { mode } => {
            if navigation.minor_closeup_restore_scale().is_some() {
                navigation.set_minor_closeup_restore_scale(mode);
                display_scale.set_mode(ScaleMode::Physical);
            } else {
                display_scale.set_mode(mode);
                retarget_focused_body_for_scale_mode(
                    navigation,
                    *display_scale,
                    presentation,
                    body_records,
                    FocusFrame {
                        elapsed_seconds: clock.elapsed_seconds(),
                        viewport_size: physical_viewport,
                        vertical_fov_rad: vertical_fov(projection),
                    },
                );
            }
        }
        GameAction::PauseTime => clock.set_paused(true),
        GameAction::ResumeTime => clock.set_paused(false),
        GameAction::SetSimulationTime { elapsed_seconds } => {
            clock
                .set_elapsed_seconds(elapsed_seconds)
                .map_err(|error| error.to_string())?;
            ring_motion_clock.seek_to_sandbox_time(elapsed_seconds, clock.time_scale());
        }
        GameAction::SetAmbientLight {
            color_srgb,
            brightness,
        } => {
            ambient_light.color = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]);
            ambient_light.brightness = brightness;
        }
        GameAction::SetBodyMass { .. }
        | GameAction::SetBodyRadius { .. }
        | GameAction::SetStarLuminosity { .. }
        | GameAction::SetBodySpin { .. }
        | GameAction::SetBodyOrbit { .. }
        | GameAction::SetFrameOrbit { .. }
        | GameAction::SetFramePairOrbit { .. }
        | GameAction::RegenerateMinorBodyAppearance { .. }
        | GameAction::RegenerateSystem { .. } => {
            return Err("this action must use its dedicated action handler".to_owned());
        }
    }
    Ok(())
}
