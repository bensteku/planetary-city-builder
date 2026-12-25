use super::{
    input::process_navigation_input,
    navigation::update_navigation_camera,
    state::{PresentationState, SelectionIndicator, SystemCamera, UiOverlayState},
};
use crate::presentation::actions::GameAction;
use crate::presentation::{DisplayScale, actions::ActionQueue, navigation::NavigationState};
use crate::universe::SandboxClock;
use bevy::prelude::*;

#[test]
fn navigation_systems_run_in_a_headless_world() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::input::InputPlugin)
        .init_resource::<NavigationState>()
        .init_resource::<SandboxClock>()
        .init_resource::<ActionQueue>()
        .init_resource::<DisplayScale>()
        .init_resource::<PresentationState>()
        .init_resource::<UiOverlayState>()
        .add_systems(
            Update,
            (process_navigation_input, update_navigation_camera).chain(),
        );
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn((
        Camera::default(),
        Projection::Perspective(PerspectiveProjection::default()),
        GlobalTransform::IDENTITY,
        Transform::default(),
        SystemCamera,
    ));
    app.world_mut().spawn((
        SelectionIndicator::default(),
        Gizmo::default(),
        Transform::default(),
        Visibility::Hidden,
    ));

    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyH);
    app.world_mut().run_schedule(Update);

    assert!(matches!(
        app.world_mut()
            .resource_mut::<ActionQueue>()
            .pop_next_for_frame()
            .map(|queued| queued.action),
        Some(GameAction::ToggleHabitabilityOverlay)
    ));
}
use bevy::window::PrimaryWindow;
