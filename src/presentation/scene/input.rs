use super::{
    camera_aim::camera_transform,
    navigation::{body_candidates, vertical_fov},
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
};
use crate::presentation::{
    actions::{ActionQueue, GameAction},
    navigation::{NavigationMode, NavigationState, PickRay, pick_body},
};
use crate::universe::{GenerationConfig, GlobalUniverse, SandboxClock};
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{MouseMotion, MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use rand::{TryRng, rngs::SysRng};

pub(super) fn advance_sandbox_clock(time: Res<Time<Real>>, mut clock: ResMut<SandboxClock>) {
    if let Err(error) = clock.advance(time.delta_secs_f64()) {
        error!("sandbox clock failed to advance: {error}");
    }
}

#[derive(SystemParam)]
pub(super) struct NavigationInput<'w, 's> {
    mouse_buttons: Res<'w, ButtonInput<MouseButton>>,
    keyboard: Res<'w, ButtonInput<KeyCode>>,
    scroll_pixels_per_line: Res<'w, MouseScrollPixelsPerLine>,
    mouse_motion: MessageReader<'w, 's, MouseMotion>,
    mouse_wheel: MessageReader<'w, 's, MouseWheel>,
    window: PrimaryWindowSingle<'w, 's>,
    camera: SceneCameraSingle<'w, 's>,
    navigation: ResMut<'w, NavigationState>,
    actions: ResMut<'w, ActionQueue>,
    presentation: Res<'w, PresentationState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
}

pub(super) fn process_navigation_input(input: NavigationInput) {
    let NavigationInput {
        mouse_buttons,
        keyboard,
        scroll_pixels_per_line,
        mut mouse_motion,
        mut mouse_wheel,
        window,
        camera,
        mut navigation,
        mut actions,
        presentation,
        global_universe,
    } = input;
    let (camera, _, projection) = *camera;
    let logical_viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    if keyboard.just_pressed(KeyCode::KeyR) {
        match SysRng.try_next_u64() {
            Ok(seed) => actions.push_local(GameAction::RegenerateSystem {
                seed,
                config: GenerationConfig::default(),
            }),
            Err(error) => {
                error!("could not draw a random system seed from the operating system: {error}")
            }
        }
    }

    if keyboard.just_pressed(KeyCode::KeyG) {
        match SysRng.try_next_u64() {
            Ok(world_seed) => match global_universe.as_deref() {
                Some(universe) => actions.push_local(GameAction::RebuildGlobalUniverse {
                    world_seed,
                    settings: universe.settings(),
                }),
                None => error!(
                    "could not rebuild global universe: global universe state is not installed"
                ),
            },
            Err(error) => {
                error!(
                    "could not draw a random global-universe seed from the operating system: {error}"
                )
            }
        }
    }

    if keyboard.just_pressed(KeyCode::Escape) {
        if navigation.mode == NavigationMode::Overview {
            actions.push_local(GameAction::ClearSelection);
        } else {
            actions.push_local(GameAction::ReturnToOverview);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyS) {
        actions.push_local(GameAction::CycleScaleMode);
    }

    if keyboard.just_pressed(KeyCode::KeyU) {
        actions.push_local(GameAction::CycleUiOverlayMode);
    }

    if keyboard.just_pressed(KeyCode::KeyH) {
        actions.push_local(GameAction::ToggleHabitabilityOverlay);
    }

    if keyboard.just_pressed(KeyCode::KeyI) {
        actions.push_local(GameAction::CycleMajorBodyLookTarget);
    }

    if keyboard.just_pressed(KeyCode::KeyT) {
        actions.push_local(GameAction::CycleSimulationSpeed);
    }

    if keyboard.just_pressed(KeyCode::KeyJ)
        && navigation.mode == NavigationMode::Focused
        && let Some(body_id) = navigation.selected_body
        && presentation.bodies.iter().any(|body| {
            body.body_id == body_id && body.kind == crate::universe::BodyKind::MinorMoon
        })
    {
        actions.push_local(GameAction::RegenerateMinorBodyAppearance { body_id });
    }

    if keyboard.just_pressed(KeyCode::Space) {
        actions.push_local(GameAction::TogglePause);
    }

    if mouse_buttons.just_pressed(MouseButton::Left) {
        navigation.left_dragged = false;
        navigation.left_drag_accumulated = Vec2::ZERO;
        navigation.left_drag_distance = 0.0;
    }

    let (mouse_delta_physical, mouse_path_length) = mouse_motion
        .read()
        .fold((Vec2::ZERO, 0.0), |(sum, distance), event| {
            (sum + event.delta, distance + event.delta.length())
        });
    if mouse_buttons.pressed(MouseButton::Left) && mouse_delta_physical != Vec2::ZERO {
        navigation.left_drag_accumulated += mouse_delta_physical;
        navigation.left_drag_distance += mouse_path_length;
        if !navigation.left_dragged && navigation.left_drag_distance >= 5.0 {
            navigation.left_dragged = true;
            let accumulated = navigation.left_drag_accumulated;
            actions.push_local(GameAction::OrbitCamera {
                delta_physical_px: accumulated.to_array(),
            });
            navigation.left_drag_accumulated = Vec2::ZERO;
        } else if navigation.left_dragged {
            actions.push_local(GameAction::OrbitCamera {
                delta_physical_px: mouse_delta_physical.to_array(),
            });
            navigation.left_drag_accumulated = Vec2::ZERO;
        }
    }

    if mouse_buttons.pressed(MouseButton::Right) && mouse_delta_physical != Vec2::ZERO {
        actions.push_local(GameAction::PanCamera {
            delta_physical_px: mouse_delta_physical.to_array(),
        });
    }

    let interaction_camera_transform =
        GlobalTransform::from(camera_transform(&navigation, &presentation));
    let scroll_steps = mouse_wheel.read().fold(0.0, |sum, event| {
        sum + match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / *scroll_pixels_per_line,
        }
    });
    if scroll_steps != 0.0 {
        actions.push_local(GameAction::ZoomCamera {
            wheel_steps: scroll_steps,
        });
    }

    if mouse_buttons.just_released(MouseButton::Left) {
        if !navigation.left_dragged
            && let Some(cursor_position) = window.cursor_position()
            && let Ok(ray) =
                camera.viewport_to_world(&interaction_camera_transform, cursor_position)
        {
            let selected = pick_body(
                PickRay {
                    origin: ray.origin,
                    direction: ray.direction.as_vec3(),
                },
                body_candidates(&presentation),
                logical_viewport.y,
                vertical_fov(projection),
                8.0,
            );
            if let Some(body_id) = selected {
                info!("selected {body_id}");
                actions.push_local(GameAction::FocusBody { body_id });
            } else {
                actions.push_local(GameAction::ClearSelection);
            }
        }
        navigation.left_dragged = false;
        navigation.left_drag_accumulated = Vec2::ZERO;
        navigation.left_drag_distance = 0.0;
    }
}
