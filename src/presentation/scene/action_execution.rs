use super::{
    action_application::{apply_game_action, apply_physical_edit, is_physical_edit_action},
    appearance::{CloudWindSpeedMultiplier, SolarMappedMaterial},
    geometry::MinorBodyShapeMeshCache,
    habitability_overlay::HabitabilityOverlayState,
    interstellar_view::InterstellarViewState,
    minor_body_regeneration::regenerate_focused_minor_body_appearance,
    navigation::{focused_minor_body_id, vertical_fov},
    ring_motion::RingMotionClock,
    starfield_view::StarfieldViewConfig,
    state::{
        PendingReplacement, PendingSystemReplacement, PresentationState, PrimaryWindowSingle,
        RegenerationDiagnostics, SceneCameraSingle, UiOverlayState,
    },
    system_generation::generate_system_with_console_progress,
    system_handoff::{prepare_locked_system_handoff, prepare_system_view_mode},
};
use crate::presentation::{
    DisplayScale,
    actions::{ActionQueue, GameAction, MAX_ACTIONS_PER_FRAME},
    navigation::NavigationState,
};
use crate::universe::{
    BodyRecord, GeneratedSystemMetadata, GlobalUniverse, HabitabilityScreenRuntime,
    OrbitalFrameRecord, SandboxClock, generate_global_universe,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::time::Instant;

#[derive(SystemParam)]
pub(super) struct GameActionExecution<'w, 's> {
    time: Res<'w, Time<Real>>,
    window: PrimaryWindowSingle<'w, 's>,
    camera: SceneCameraSingle<'w, 's>,
    navigation: ResMut<'w, NavigationState>,
    display_scale: ResMut<'w, DisplayScale>,
    clock: ResMut<'w, SandboxClock>,
    ring_motion_clock: ResMut<'w, RingMotionClock>,
    cloud_wind_speed_multiplier: ResMut<'w, CloudWindSpeedMultiplier>,
    ambient_light: ResMut<'w, GlobalAmbientLight>,
    actions: ResMut<'w, ActionQueue>,
    presentation: ResMut<'w, PresentationState>,
    ui_overlays: ResMut<'w, UiOverlayState>,
    habitability_overlay: ResMut<'w, HabitabilityOverlayState>,
    view_state: ResMut<'w, InterstellarViewState>,
    system_metadata: Res<'w, GeneratedSystemMetadata>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    starfield_view_config: Option<ResMut<'w, StarfieldViewConfig>>,
    habitability_screen: ResMut<'w, HabitabilityScreenRuntime>,
    minor_body_mesh_cache: ResMut<'w, MinorBodyShapeMeshCache>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<SolarMappedMaterial>>,
    pending_replacement: ResMut<'w, PendingSystemReplacement>,
    diagnostics: ResMut<'w, RegenerationDiagnostics>,
    body_records: ParamSet<
        'w,
        's,
        (
            Query<'w, 's, &'static BodyRecord>,
            Query<'w, 's, &'static mut BodyRecord>,
        ),
    >,
    frame_records: ParamSet<
        'w,
        's,
        (
            Query<'w, 's, &'static OrbitalFrameRecord>,
            Query<'w, 's, &'static mut OrbitalFrameRecord>,
        ),
    >,
}

pub(super) fn process_game_actions(context: GameActionExecution) {
    let GameActionExecution {
        time,
        window,
        camera,
        mut navigation,
        mut display_scale,
        mut clock,
        mut ring_motion_clock,
        mut cloud_wind_speed_multiplier,
        mut ambient_light,
        mut actions,
        mut presentation,
        mut ui_overlays,
        mut habitability_overlay,
        mut view_state,
        system_metadata,
        global_universe,
        mut starfield_view_config,
        mut habitability_screen,
        mut minor_body_mesh_cache,
        mut meshes,
        mut materials,
        mut pending_replacement,
        mut diagnostics,
        mut body_records,
        mut frame_records,
    } = context;
    if view_state.is_interstellar() {
        display_scale.force_adaptive();
    } else if display_scale.adaptive_forced()
        && !view_state.adaptive_return_pending()
        && view_state
            .system_lock()
            .is_none_or(|lock| lock.approach_progress >= 1.0 && lock.driver.is_none())
    {
        display_scale.restore_preferred_mode();
    }
    let (camera, _, projection) = *camera;
    let logical_viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    let physical_viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    for _ in 0..MAX_ACTIONS_PER_FRAME {
        let Some(command) = actions.pop_next_for_frame() else {
            break;
        };
        let mut defer_completion = false;
        let zoom_starts_system_entry = matches!(
            command.action,
            GameAction::ZoomCamera { wheel_steps } if wheel_steps > 0.0
        ) && view_state.is_interstellar()
            && view_state.waiting_at_system_entry_threshold();
        let zoom_starts_interstellar_return = matches!(
            command.action,
            GameAction::ZoomCamera { wheel_steps } if wheel_steps < 0.0
        ) && !view_state.is_interstellar()
            && navigation.mode == crate::presentation::navigation::NavigationMode::Overview
            && view_state.at_system_return_threshold(
                navigation.pose.distance,
                navigation.overview_max_distance(),
            );
        let should_prepare_locked_target =
            matches!(command.action, GameAction::ZoomCamera { .. }) && view_state.is_interstellar();
        if let GameAction::SetViewMode {
            mode,
            transition_policy: crate::presentation::actions::ViewTransitionPolicy::Animated,
        } = command.action
        {
            let crosses_view_boundary = match mode {
                crate::presentation::actions::PresentationViewMode::System => {
                    view_state.is_interstellar()
                }
                crate::presentation::actions::PresentationViewMode::Interstellar => {
                    !view_state.is_interstellar()
                }
            };
            if crosses_view_boundary && navigation.return_to_system_overview() {
                actions.push_existing_front(command);
                break;
            }
            if crosses_view_boundary
                && mode == crate::presentation::actions::PresentationViewMode::Interstellar
            {
                display_scale.force_adaptive();
                if display_scale.mode_transition_progress().is_some() {
                    view_state.set_adaptive_return_pending(true);
                    actions.push_existing_front(command);
                    break;
                }
                view_state.set_adaptive_return_pending(false);
            }
        }
        let mut result = if let GameAction::RebuildGlobalUniverse {
            world_seed,
            settings,
        } = command.action
        {
            if pending_replacement.0.is_some() {
                Err("a scene replacement is already pending".to_owned())
            } else if global_universe.is_none() {
                Err("global universe state is not installed".to_owned())
            } else {
                let generation_start = Instant::now();
                let generated = build_global_universe_replacement(
                    world_seed,
                    settings,
                    system_metadata.id,
                    starfield_view_config.as_deref(),
                );
                diagnostics.generation_ms =
                    Some(generation_start.elapsed().as_secs_f64() * 1_000.0);
                match generated {
                    Ok((universe, system, starfield_view_config)) => {
                        pending_replacement.0 = Some(PendingReplacement {
                            system,
                            action: command.action,
                            global_universe: Some(universe),
                            starfield_view_config: Some(starfield_view_config),
                            progressive_system_handoff: false,
                            #[cfg(feature = "dev-control")]
                            request_id: command.request_id.clone(),
                        });
                        defer_completion = true;
                        Ok(())
                    }
                    Err(error) => Err(format!("global universe rebuild failed: {error}")),
                }
            }
        } else if let GameAction::RegenerateSystem { seed, config } = command.action {
            if pending_replacement.0.is_some() {
                Err("a scene replacement is already pending".to_owned())
            } else if global_universe
                .as_ref()
                .is_some_and(|universe| universe.system(system_metadata.id).is_none())
            {
                Err(format!(
                    "active system {} is missing from the global catalog",
                    system_metadata.id.0
                ))
            } else {
                let generation_start = Instant::now();
                let generated =
                    generate_system_with_console_progress(system_metadata.id, seed, &config);
                diagnostics.generation_ms =
                    Some(generation_start.elapsed().as_secs_f64() * 1_000.0);
                match generated {
                    Ok(system) => {
                        pending_replacement.0 = Some(PendingReplacement {
                            system,
                            action: command.action,
                            global_universe: None,
                            starfield_view_config: None,
                            progressive_system_handoff: false,
                            #[cfg(feature = "dev-control")]
                            request_id: command.request_id.clone(),
                        });
                        defer_completion = true;
                        Ok(())
                    }
                    Err(error) => Err(format!("system generation failed: {error}")),
                }
            }
        } else if let GameAction::SetViewMode {
            mode,
            transition_policy,
        } = command.action
        {
            if pending_replacement.0.is_some() {
                Err("a scene replacement is already pending".to_owned())
            } else {
                let preparation_start = Instant::now();
                #[cfg(feature = "dev-control")]
                let request_id = command.request_id.clone();
                #[cfg(not(feature = "dev-control"))]
                let request_id = None;
                let frame_result = match (transition_policy, mode) {
                    (
                        crate::presentation::actions::ViewTransitionPolicy::Immediate,
                        crate::presentation::actions::PresentationViewMode::System,
                    ) if view_state.is_interstellar() => {
                        let result = prepare_system_view_mode(
                            command.action,
                            false,
                            request_id,
                            &mut view_state,
                            &system_metadata,
                            global_universe.as_deref(),
                            starfield_view_config.as_deref_mut(),
                        );
                        if result.as_ref().is_ok_and(Option::is_none) {
                            display_scale.restore_preferred_mode();
                        }
                        result
                    }
                    (crate::presentation::actions::ViewTransitionPolicy::Immediate, target) => {
                        match target {
                            crate::presentation::actions::PresentationViewMode::Interstellar => {
                                display_scale.force_adaptive();
                            }
                            crate::presentation::actions::PresentationViewMode::System => {
                                display_scale.restore_preferred_mode();
                            }
                        }
                        view_state.set_immediate_transition_endpoint(target);
                        Ok(None)
                    }
                    (
                        crate::presentation::actions::ViewTransitionPolicy::Animated,
                        crate::presentation::actions::PresentationViewMode::System,
                    ) if view_state.is_interstellar() => {
                        display_scale.force_adaptive();
                        let start = view_state.begin_animated_entry(
                            camera,
                            logical_viewport,
                            vertical_fov(projection),
                            physical_viewport.x as f32 / physical_viewport.y.max(1) as f32,
                        );
                        match start {
                            Ok((_, created_lock)) => {
                                let result = prepare_system_view_mode(
                                    command.action,
                                    true,
                                    request_id,
                                    &mut view_state,
                                    &system_metadata,
                                    global_universe.as_deref(),
                                    starfield_view_config.as_deref_mut(),
                                );
                                if result.is_err() && created_lock {
                                    view_state.cancel_unprepared_animated_lock();
                                }
                                result
                            }
                            Err(error) => Err(error),
                        }
                    }
                    (
                        crate::presentation::actions::ViewTransitionPolicy::Animated,
                        crate::presentation::actions::PresentationViewMode::System,
                    ) => {
                        view_state.set_animated_target(1.0);
                        Ok(None)
                    }
                    (
                        crate::presentation::actions::ViewTransitionPolicy::Animated,
                        crate::presentation::actions::PresentationViewMode::Interstellar,
                    ) if view_state.is_interstellar() => {
                        display_scale.force_adaptive();
                        view_state.set_animated_target(0.0);
                        Ok(None)
                    }
                    (
                        crate::presentation::actions::ViewTransitionPolicy::Animated,
                        crate::presentation::actions::PresentationViewMode::Interstellar,
                    ) => {
                        display_scale.force_adaptive();
                        view_state
                            .begin_animated_return(
                                camera,
                                logical_viewport,
                                vertical_fov(projection),
                                physical_viewport.x as f32 / physical_viewport.y.max(1) as f32,
                                system_metadata.id,
                            )
                            .map(|()| None)
                    }
                };
                diagnostics.generation_ms =
                    Some(preparation_start.elapsed().as_secs_f64() * 1_000.0);
                match frame_result {
                    Ok(Some(replacement)) => {
                        pending_replacement.0 = Some(replacement);
                        defer_completion = true;
                        Ok(())
                    }
                    Ok(None) => Ok(()),
                    Err(error) => Err(error),
                }
            }
        } else if let GameAction::RegenerateMinorBodyAppearance { body_id } = command.action {
            let mut body_records = body_records.p1();
            let result = regenerate_focused_minor_body_appearance(
                body_id,
                &navigation,
                &mut presentation,
                &mut body_records,
                &system_metadata,
                &mut minor_body_mesh_cache,
                &mut meshes,
                &mut materials,
            );
            if result.is_ok() {
                presentation.invalidate_orbit_clearance_layout();
            }
            result
        } else if is_physical_edit_action(command.action) {
            let mut body_records = body_records.p1();
            let mut frame_records = frame_records.p1();
            let result = apply_physical_edit(
                command.action,
                &mut body_records,
                &mut frame_records,
                &presentation,
                &system_metadata,
                &mut habitability_screen,
            );
            if result.is_ok() {
                presentation.invalidate_orbit_clearance_layout();
            }
            result
        } else {
            let body_records = body_records.p0();
            apply_game_action(
                command.action,
                &mut navigation,
                &mut display_scale,
                &mut clock,
                &mut ring_motion_clock,
                &mut cloud_wind_speed_multiplier,
                &mut ambient_light,
                camera,
                projection,
                logical_viewport,
                physical_viewport.as_vec2(),
                &mut presentation,
                &mut ui_overlays,
                &mut view_state,
                global_universe.as_deref(),
                &mut habitability_overlay,
                &body_records,
            )
        };
        if result.is_ok()
            && should_prepare_locked_target
            && let Some(lock) = view_state.system_lock()
            && view_state.prepared_system_handoff(lock.system_id).is_none()
        {
            let preparation_start = Instant::now();
            let prepared = prepare_locked_system_handoff(
                &mut view_state,
                &system_metadata,
                global_universe.as_deref(),
                starfield_view_config.as_deref(),
            );
            diagnostics.generation_ms = Some(preparation_start.elapsed().as_secs_f64() * 1_000.0);
            result = match prepared {
                Ok(()) => Ok(()),
                Err(error) => {
                    view_state.rollback_prepared_system_handoff(lock.system_id);
                    Err(error)
                }
            };
        }
        if result.is_ok()
            && (zoom_starts_system_entry || zoom_starts_interstellar_return)
            && !actions.push_local_front(GameAction::SetViewMode {
                mode: if zoom_starts_system_entry {
                    crate::presentation::actions::PresentationViewMode::System
                } else {
                    crate::presentation::actions::PresentationViewMode::Interstellar
                },
                transition_policy: crate::presentation::actions::ViewTransitionPolicy::Animated,
            })
        {
            warn!("could not queue animated view transition after zoom reached its lock threshold");
        }
        if let Err(message) = &result {
            warn!("game action rejected: {message}");
        }
        #[cfg(feature = "dev-control")]
        if !defer_completion {
            actions.complete(command.request_id, command.action, result);
        }

        #[cfg(not(feature = "dev-control"))]
        let _ = result;
        if defer_completion {
            break;
        }
    }

    let minor_focus_zoom_range = focused_minor_body_id(&navigation, &presentation)
        .and_then(|_| navigation.focused_zoom_range());
    display_scale.advance_with_minor_focus_zoom_range(
        time.delta_secs(),
        navigation.pose.distance,
        minor_focus_zoom_range,
    );
    if habitability_screen.bypass_change_detection().poll_rebuild() {
        habitability_screen.set_changed();
    }
}

fn build_global_universe_replacement(
    world_seed: u64,
    settings: crate::universe::GlobalUniverseSettings,
    current_system_id: crate::universe::SystemId,
    current_starfield_view: Option<&StarfieldViewConfig>,
) -> Result<
    (
        GlobalUniverse,
        crate::universe::GeneratedSystem,
        StarfieldViewConfig,
    ),
    String,
> {
    let current_starfield_view = current_starfield_view
        .ok_or_else(|| "starfield view configuration is not installed".to_owned())?;
    let universe = generate_global_universe(world_seed, settings)
        .map_err(|error| format!("global universe generation failed: {error}"))?;
    let active_system = universe
        .system(current_system_id)
        .or_else(|| universe.systems().next())
        .ok_or_else(|| "generated global universe has no active system".to_owned())?;
    let system = active_system.system().clone();
    let starfield_view = StarfieldViewConfig::new(
        universe.starfield().clone(),
        active_system.localization().starfield_view_input(),
        current_starfield_view.presentation_settings(),
    )
    .map_err(|error| format!("starfield view rebuild failed: {error}"))?;

    Ok((universe, system, starfield_view))
}

#[cfg(test)]
mod tests;
