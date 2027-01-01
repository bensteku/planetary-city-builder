use super::{
    appearance::CloudWindSpeedMultiplier,
    camera_aim::{camera_transform, look_at_body, next_major_body_look_target},
    frame_edit::apply_frame_edit,
    habitability_overlay::HabitabilityOverlayState,
    interstellar_view::InterstellarViewState,
    navigation::{
        FocusFrame, body_candidates, focus_target_for_body, focused_minor_body_id,
        navigation_anchor_position, refresh_focused_zoom_minimum_distance,
        retarget_focused_body_for_scale_mode, vertical_fov,
    },
    ring_motion::RingMotionClock,
    state::{PresentationState, UiOverlayState},
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    actions::GameAction,
    navigation::{BODY_PICK_TOLERANCE_PIXELS, NavigationState, PickRay, pick_body},
};
use crate::universe::{
    BodyKind, BodyRecord, ColonyNetworkState, DEFAULT_SANDBOX_TIME_SCALE, GeneratedSystemMetadata,
    HabitabilityScreenRuntime, OrbitalFrameRecord, SandboxClock,
};
use bevy::prelude::*;

const SIMULATION_TIME_PRESETS: [(f64, &str); 8] = [
    (DEFAULT_SANDBOX_TIME_SCALE, "1 second per real second"),
    (3.0, "3 seconds per real second"),
    (60.0, "1 minute per real second"),
    (3_600.0, "1 hour per real second"),
    (21_600.0, "6 hours per real second"),
    (43_200.0, "12 hours per real second"),
    (86_400.0, "1 day per real second"),
    (604_800.0, "1 week per real second"),
];

fn next_simulation_time_preset(current_time_scale: f64) -> (f64, &'static str) {
    let next_index = SIMULATION_TIME_PRESETS
        .iter()
        .position(|(time_scale, _)| *time_scale == current_time_scale)
        .map_or(0, |index| (index + 1) % SIMULATION_TIME_PRESETS.len());
    SIMULATION_TIME_PRESETS[next_index]
}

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
    metadata: &GeneratedSystemMetadata,
    habitability_screen: &mut HabitabilityScreenRuntime,
) -> Result<(), String> {
    if is_frame_edit_action(action) {
        apply_frame_edit(
            action,
            body_records,
            frame_records,
            presentation,
            metadata,
            habitability_screen,
        )
    } else {
        super::body_edit::apply_body_edit(
            action,
            body_records,
            frame_records,
            presentation,
            metadata,
            habitability_screen,
        )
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
    ui_overlays: &mut UiOverlayState,
    view_state: &mut InterstellarViewState,
    global_universe: Option<&crate::universe::GlobalUniverse>,
    habitability_overlay: &mut HabitabilityOverlayState,
    colony_network: &mut ColonyNetworkState,
    body_records: &Query<&BodyRecord>,
) -> Result<(), String> {
    action.validate()?;
    let transition_progress = view_state.system_lock().map(|lock| lock.approach_progress);
    if transition_progress.is_some_and(|progress| progress > 0.0 && progress < 1.0)
        && matches!(
            action,
            GameAction::OrbitCamera { .. } | GameAction::PanCamera { .. }
        )
    {
        return Ok(());
    }
    if view_state.is_interstellar() {
        match action {
            GameAction::OrbitCamera { delta_physical_px } => {
                view_state.orbit_camera(
                    camera,
                    Vec2::from_array(delta_physical_px),
                    physical_viewport,
                    logical_viewport,
                    vertical_fov(projection),
                );
                return Ok(());
            }
            GameAction::PanCamera { delta_physical_px } => {
                view_state.pan_camera(
                    camera,
                    Vec2::from_array(delta_physical_px),
                    physical_viewport,
                    logical_viewport,
                    vertical_fov(projection),
                );
                return Ok(());
            }
            GameAction::ZoomCamera { wheel_steps } => {
                view_state.zoom_camera(
                    wheel_steps,
                    camera,
                    logical_viewport,
                    vertical_fov(projection),
                    physical_viewport.x / physical_viewport.y.max(1.0),
                );
                return Ok(());
            }
            _ => {}
        }
    }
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
            presentation.render_frame.origin_display,
            presentation.system_pan_radius,
            body_candidates(presentation),
        ),
        GameAction::ZoomCamera { wheel_steps } => {
            let mut system_wheel_steps = wheel_steps;
            if transition_progress.is_some_and(|progress| progress < 1.0) {
                return Ok(());
            }
            if transition_progress == Some(1.0) && wheel_steps < 0.0 {
                if navigation.focus_zoom_out_limit_reached() {
                    navigation.return_to_overview();
                    return Ok(());
                }
                if navigation.mode == crate::presentation::navigation::NavigationMode::Overview {
                    system_wheel_steps = view_state.split_system_zoom_out(
                        wheel_steps,
                        navigation.pose.distance,
                        navigation.overview_max_distance(),
                    );
                    if system_wheel_steps == 0.0 {
                        return Ok(());
                    }
                }
            }
            refresh_focused_zoom_minimum_distance(
                navigation,
                *display_scale,
                presentation,
                body_records,
                vertical_fov(projection),
            );
            let current_camera_transform = camera_transform(navigation, presentation);
            let centered_body = camera
                .viewport_to_world(
                    &GlobalTransform::from(current_camera_transform),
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
                        BODY_PICK_TOLERANCE_PIXELS,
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
                    let local_body_center = *presentation.display_positions.get(body_index)?;
                    let radius = display_scale.map_body_radius_blended(
                        body.radius_m,
                        body.kind,
                        display_scale.focus_radius_blend(),
                    );
                    let max_view_fraction =
                        display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
                    let camera_position = current_camera_transform.translation;
                    let view_direction = current_camera_transform.forward().as_vec3();
                    let body_depth_from_camera =
                        (local_body_center - camera_position).dot(view_direction);
                    // Convert the camera-space depth to the body's offset from the orbit target.
                    let body_depth_from_pose_target =
                        body_depth_from_camera - navigation.pose.distance;
                    let framing_distance =
                        radius / (max_view_fraction * (vertical_fov(projection) * 0.5).tan());
                    let compact_object_physical_weight =
                        if matches!(body.kind, BodyKind::WhiteDwarf | BodyKind::NeutronStar) {
                            display_scale.mode_weight(ScaleMode::Physical)
                        } else {
                            0.0
                        };
                    let minimum_distance_floor = 1.0e-5
                        + (DisplayScale::MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS - 1.0e-5)
                            * compact_object_physical_weight;
                    Some(
                        (framing_distance - body_depth_from_pose_target)
                            .max(minimum_distance_floor),
                    )
                })
                .unwrap_or(10.0);
            let overview_maximum_distance = navigation.overview_max_distance();
            let bypass_collision_for_minor_moon_focus =
                wheel_steps > 0.0 && focused_minor_body_id(navigation, presentation).is_some();
            navigation.zoom(
                system_wheel_steps,
                anchor_position,
                presentation.render_frame.origin_display,
                overview_minimum_distance,
                overview_maximum_distance,
                body_candidates(presentation),
                bypass_collision_for_minor_moon_focus,
            );
        }
        GameAction::FocusBody { body_id } => {
            if !presentation
                .bodies
                .iter()
                .any(|body| body.body_id == body_id)
            {
                return Err(format!(
                    "body {body_id} does not exist in the current scene"
                ));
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
            navigation.start_focus(focus_target);
        }
        GameAction::LookAtBody { body_id } => {
            look_at_body(body_id, navigation, presentation, anchor_position)?;
        }
        GameAction::CycleMajorBodyLookTarget => {
            let body_id = next_major_body_look_target(navigation, presentation)
                .ok_or_else(|| "the current scene has no major bodies to look at".to_owned())?;
            look_at_body(body_id, navigation, presentation, anchor_position)?;
            info!("camera look target: {body_id}");
        }
        GameAction::ReturnToOverview => navigation.return_to_overview(),
        GameAction::ClearSelection => navigation.clear_selection(),
        GameAction::CycleUiOverlayMode => {
            info!("UI overlay mode: {}", ui_overlays.cycle().as_str());
        }
        GameAction::ToggleHabitabilityOverlay => {
            let enabled = habitability_overlay.toggle();
            info!(
                "habitability overlay: {}",
                if enabled { "enabled" } else { "disabled" }
            );
        }
        GameAction::CycleScaleMode => {
            let effective_mode = display_scale.mode();
            info!("scale mode: {:?}", display_scale.cycle_mode());
            if display_scale.mode() != effective_mode {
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
            let (time_scale, label) = next_simulation_time_preset(clock.time_scale());
            clock
                .set_time_scale(time_scale)
                .map_err(|error| error.to_string())?;
            info!("simulation speed: {label}");
        }
        GameAction::CycleCloudWindSpeedMultiplier => {
            let multiplier = cloud_wind_speed_multiplier.cycle(clock.elapsed_seconds())?;
            info!("gas giant cloud wind speed multiplier: {multiplier}x");
        }
        GameAction::SetScaleMode { mode } => {
            let effective_mode = display_scale.mode();
            display_scale.request_mode(mode);
            if display_scale.mode() != effective_mode {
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
        GameAction::SetViewMode { mode, .. } => {
            match mode {
                crate::presentation::actions::PresentationViewMode::Interstellar => {
                    display_scale.force_adaptive();
                }
                crate::presentation::actions::PresentationViewMode::System => {
                    // Entering-system scale restoration runs after the view transition completes.
                }
            }
            view_state.set_mode(mode);
        }
        GameAction::SelectSystem { system_id } => {
            if view_state.system_lock().is_some() {
                return Err("system selection cannot change while a system is locked".to_owned());
            }
            if global_universe.is_none_or(|universe| universe.system(system_id).is_none()) {
                return Err(format!(
                    "system {system_id:?} does not exist in the generated catalog"
                ));
            }
            if !view_state.select_system(system_id) {
                return Err(format!(
                    "system {system_id:?} has no selectable marker in the interstellar view"
                ));
            }
        }
        GameAction::ClearSystemSelection => {
            if !view_state.clear_system_selection() {
                return Err(
                    "system selection cannot be cleared while a system is locked".to_owned(),
                );
            }
        }
        GameAction::TogglePause => {
            let paused = !clock.is_paused();
            clock.set_paused(paused);
            info!("simulation {}", if paused { "paused" } else { "resumed" });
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
        GameAction::EstablishColony { body_id } => {
            let record = presentation
                .bodies
                .iter()
                .find(|body| body.body_id == body_id)
                .and_then(|body| body_records.get(body.domain_entity).ok())
                .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
            let colony = colony_network.establish_colony(record, clock.elapsed_seconds())?;
            let system_id = colony.system_id;
            info!("established colony '{}' on {body_id}", colony.name);
            if let Some(target) = colony_network.next_colony_target(system_id, body_id, body_id) {
                let _ = colony_network.launch_rocket(
                    system_id,
                    body_id,
                    target,
                    clock.elapsed_seconds(),
                    0.0,
                    true,
                );
            }
        }
        GameAction::LaunchRocket {
            origin_body_id,
            destination_body_id,
        } => {
            if !presentation
                .bodies
                .iter()
                .any(|b| b.body_id == origin_body_id)
                || !presentation
                    .bodies
                    .iter()
                    .any(|b| b.body_id == destination_body_id)
            {
                return Err(
                    "origin and destination bodies must exist in the current scene".to_owned(),
                );
            }
            let rocket = colony_network.launch_rocket(
                origin_body_id.system,
                origin_body_id,
                destination_body_id,
                clock.elapsed_seconds(),
                0.0,
                false,
            )?;
            info!(
                "launched rocket #{} ({}) from {origin_body_id} to {destination_body_id}",
                rocket.id.0, rocket.cargo_label
            );
        }
        GameAction::SetBodyMass { .. }
        | GameAction::SetBodyRadius { .. }
        | GameAction::SetStarLuminosity { .. }
        | GameAction::SetBodySpin { .. }
        | GameAction::SetBodyOrbit { .. }
        | GameAction::SetFrameOrbit { .. }
        | GameAction::SetFramePairOrbit { .. }
        | GameAction::RegenerateMinorBodyAppearance { .. }
        | GameAction::RegenerateSystem { .. }
        | GameAction::RebuildGlobalUniverse { .. } => {
            return Err("this action must use its dedicated action handler".to_owned());
        }
    }
    Ok(())
}
