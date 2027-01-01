use bevy::{
    ecs::system::SystemParam,
    input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};
use rand::{TryRng, rngs::SysRng};

use super::theme::UiPalette;
use crate::presentation::{
    ScaleMode,
    actions::{ActionQueue, GameAction, PresentationViewMode, ViewTransitionPolicy},
    scene::InterstellarViewState,
};
use crate::universe::{BodyId, GenerationConfig, GlobalUniverse, SystemId};

/// Local, non-authoritative UI chrome state (drawers and overlays).
#[derive(Resource, Default)]
pub(crate) struct UiChromeState {
    pub(crate) navigator_open: bool,
    pub(crate) help_open: bool,
    pub(crate) show_minor_moons: bool,
}

/// Tracks whether pointer/scroll input is currently captured by UI chrome so
/// world camera orbiting, panning, zooming, and picking do not bleed through panels.
#[derive(Resource, Default)]
pub(crate) struct UiPointerCapture {
    pub(crate) pointer_over_ui: bool,
    pub(crate) mouse_press_started_on_ui: bool,
    pub(crate) scroll_consumed_by_ui: bool,
}

impl UiPointerCapture {
    pub(in crate::presentation) fn blocks_world_pointer(&self) -> bool {
        self.pointer_over_ui || self.mouse_press_started_on_ui
    }

    pub(in crate::presentation) fn blocks_world_scroll(&self) -> bool {
        self.pointer_over_ui || self.scroll_consumed_by_ui
    }
}

/// Marker attached to any visible UI container surface that should block world mouse input.
#[derive(Component)]
pub(crate) struct UiPointerBlockingPanel;

/// Marker attached to vertically scrollable UI list containers.
#[derive(Component)]
pub(crate) struct UiScrollableList {
    pub(crate) max_scroll_px: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiButtonTone {
    Standard,
    PrimaryAccent,
    Subtle,
    ListRow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UiButtonAction {
    SetViewMode(PresentationViewMode),
    SetScaleMode(ScaleMode),
    CycleOverlayMode,
    ToggleHabitability,
    TogglePause,
    CycleSimulationSpeed,
    ReturnToOverview,
    ClearSelection,
    CycleMajorBodyLookTarget,
    FocusBody(BodyId),
    SelectSystem(SystemId),
    ClearSystemSelection,
    RegenerateMinorBodyAppearance(BodyId),
    EstablishColony(BodyId),
    LaunchRocket { origin: BodyId, destination: BodyId },
    RegenerateSystem,
    RebuildGlobalUniverse,
    ToggleNavigator,
    ToggleHelp,
    ToggleMinorMoons,
}

#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct UiButton {
    pub(crate) action: UiButtonAction,
    pub(crate) tone: UiButtonTone,
    pub(crate) active: bool,
    pub(crate) disabled: bool,
}

impl UiButton {
    pub(crate) fn new(action: UiButtonAction, tone: UiButtonTone) -> Self {
        Self {
            action,
            tone,
            active: false,
            disabled: false,
        }
    }
}

pub(crate) fn interactive_bundle(action: UiButtonAction, tone: UiButtonTone) -> impl Bundle {
    (
        UiButton::new(action, tone),
        RelativeCursorPosition::default(),
        FocusPolicy::Block,
    )
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::presentation) struct UiInteractionContext<'w, 's> {
    mouse_buttons: Res<'w, ButtonInput<MouseButton>>,
    mouse_wheel: MessageReader<'w, 's, MouseWheel>,
    scroll_pixels_per_line: Res<'w, MouseScrollPixelsPerLine>,
    palette: Res<'w, UiPalette>,
    actions: ResMut<'w, ActionQueue>,
    chrome: ResMut<'w, UiChromeState>,
    pointer_capture: ResMut<'w, UiPointerCapture>,
    view_state: Res<'w, InterstellarViewState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    blocking_panels: Query<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
        ),
        (With<UiPointerBlockingPanel>, Without<UiButton>),
    >,
    scroll_lists: Query<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
            &'static UiScrollableList,
            &'static mut ScrollPosition,
        ),
    >,
    buttons: Query<
        'w,
        's,
        (
            &'static UiButton,
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
    >,
}

pub(in crate::presentation) fn handle_ui_interactions(context: UiInteractionContext) {
    let UiInteractionContext {
        mouse_buttons,
        mut mouse_wheel,
        scroll_pixels_per_line,
        palette,
        mut actions,
        mut chrome,
        mut pointer_capture,
        view_state,
        global_universe,
        blocking_panels,
        mut scroll_lists,
        mut buttons,
    } = context;

    let mut any_hovered = blocking_panels
        .iter()
        .any(|(cursor, vis)| vis.get() && cursor.cursor_over());

    let pressed_now = mouse_buttons.pressed(MouseButton::Left);
    let just_released = mouse_buttons.just_released(MouseButton::Left);
    let just_pressed = mouse_buttons.just_pressed(MouseButton::Left);

    let mut triggered_action: Option<UiButtonAction> = None;

    for (button, cursor, visibility, mut bg, mut border) in &mut buttons {
        if !visibility.get() {
            continue;
        }
        let hovered = cursor.cursor_over();
        if hovered {
            any_hovered = true;
        }

        let (target_bg, target_border) =
            resolve_button_colors(&palette, button, hovered, hovered && pressed_now);
        if bg.0 != target_bg {
            bg.0 = target_bg;
        }
        let target_border_color = BorderColor::all(target_border);
        if *border != target_border_color {
            *border = target_border_color;
        }

        if hovered
            && !button.disabled
            && just_released
            && pointer_capture.mouse_press_started_on_ui
            && triggered_action.is_none()
        {
            triggered_action = Some(button.action);
        }
    }

    if just_pressed {
        pointer_capture.mouse_press_started_on_ui = any_hovered;
    }

    // Handle scroll wheel over scrollable UI lists
    let mut scroll_consumed = false;
    let wheel_delta_px = mouse_wheel.read().fold(0.0_f32, |acc, event| {
        acc + match event.unit {
            MouseScrollUnit::Line => event.y * *scroll_pixels_per_line * 2.0,
            MouseScrollUnit::Pixel => event.y,
        }
    });
    if wheel_delta_px.abs() > 0.001 {
        for (cursor, visibility, list, mut scroll_pos) in &mut scroll_lists {
            if visibility.get() && cursor.cursor_over() {
                scroll_pos.y = (scroll_pos.y - wheel_delta_px).clamp(0.0, list.max_scroll_px);
                scroll_consumed = true;
                any_hovered = true;
            }
        }
    }

    pointer_capture.pointer_over_ui = any_hovered;
    pointer_capture.scroll_consumed_by_ui = scroll_consumed;

    if let Some(action) = triggered_action {
        dispatch_ui_action(
            action,
            &mut actions,
            &mut chrome,
            &view_state,
            global_universe.as_deref(),
        );
    }

    if just_released {
        pointer_capture.mouse_press_started_on_ui = false;
    }
}

fn resolve_button_colors(
    palette: &UiPalette,
    button: &UiButton,
    hovered: bool,
    pressed: bool,
) -> (Color, Color) {
    if button.disabled {
        return (
            palette.surface_recessed,
            Color::srgba(0.45, 0.36, 0.30, 0.18),
        );
    }
    if button.active {
        let bg = if pressed {
            Color::srgba(0.14, 0.34, 0.15, 0.92)
        } else if hovered {
            Color::srgba(0.11, 0.27, 0.12, 0.88)
        } else {
            palette.active_green_surface
        };
        return (bg, palette.active_green_border);
    }
    match button.tone {
        UiButtonTone::PrimaryAccent => {
            let bg = if pressed {
                palette.surface_pressed
            } else if hovered {
                Color::srgba(0.32, 0.14, 0.055, 0.94)
            } else {
                palette.accent_orange_surface
            };
            (bg, palette.border_accent)
        }
        UiButtonTone::Standard => {
            let bg = if pressed {
                palette.surface_pressed
            } else if hovered {
                palette.surface_hover
            } else {
                palette.surface_recessed
            };
            let border = if hovered || pressed {
                palette.border_accent
            } else {
                palette.border_subtle
            };
            (bg, border)
        }
        UiButtonTone::Subtle => {
            let bg = if pressed {
                palette.surface_pressed
            } else if hovered {
                palette.surface_hover
            } else {
                Color::NONE
            };
            let border = if hovered || pressed {
                palette.border_accent
            } else {
                Color::NONE
            };
            (bg, border)
        }
        UiButtonTone::ListRow => {
            let bg = if pressed {
                palette.surface_pressed
            } else if hovered {
                palette.surface_hover
            } else {
                Color::srgba(0.05, 0.028, 0.022, 0.55)
            };
            let border = if hovered || pressed {
                palette.border_accent
            } else {
                Color::srgba(0.88, 0.44, 0.18, 0.12)
            };
            (bg, border)
        }
    }
}

fn dispatch_ui_action(
    action: UiButtonAction,
    actions: &mut ActionQueue,
    chrome: &mut UiChromeState,
    view_state: &InterstellarViewState,
    global_universe: Option<&GlobalUniverse>,
) {
    match action {
        UiButtonAction::SetViewMode(mode) => {
            if view_state.mode() != mode {
                actions.push_local(GameAction::SetViewMode {
                    mode,
                    transition_policy: ViewTransitionPolicy::Animated,
                });
            }
        }
        UiButtonAction::SetScaleMode(mode) => {
            actions.push_local(GameAction::SetScaleMode { mode });
        }
        UiButtonAction::CycleOverlayMode => {
            actions.push_local(GameAction::CycleUiOverlayMode);
        }
        UiButtonAction::ToggleHabitability => {
            actions.push_local(GameAction::ToggleHabitabilityOverlay);
        }
        UiButtonAction::TogglePause => {
            actions.push_local(GameAction::TogglePause);
        }
        UiButtonAction::CycleSimulationSpeed => {
            actions.push_local(GameAction::CycleSimulationSpeed);
        }
        UiButtonAction::ReturnToOverview => {
            actions.push_local(GameAction::ReturnToOverview);
        }
        UiButtonAction::ClearSelection => {
            actions.push_local(GameAction::ClearSelection);
        }
        UiButtonAction::CycleMajorBodyLookTarget => {
            actions.push_local(GameAction::CycleMajorBodyLookTarget);
        }
        UiButtonAction::FocusBody(body_id) => {
            actions.push_local(GameAction::FocusBody { body_id });
        }
        UiButtonAction::SelectSystem(system_id) => {
            actions.push_local(GameAction::SelectSystem { system_id });
        }
        UiButtonAction::ClearSystemSelection => {
            actions.push_local(GameAction::ClearSystemSelection);
        }
        UiButtonAction::RegenerateMinorBodyAppearance(body_id) => {
            actions.push_local(GameAction::RegenerateMinorBodyAppearance { body_id });
        }
        UiButtonAction::EstablishColony(body_id) => {
            actions.push_local(GameAction::EstablishColony { body_id });
        }
        UiButtonAction::LaunchRocket {
            origin,
            destination,
        } => {
            actions.push_local(GameAction::LaunchRocket {
                origin_body_id: origin,
                destination_body_id: destination,
            });
        }
        UiButtonAction::RegenerateSystem => match SysRng.try_next_u64() {
            Ok(seed) => actions.push_local(GameAction::RegenerateSystem {
                seed,
                config: GenerationConfig::default(),
            }),
            Err(error) => error!("could not draw random system seed: {error}"),
        },
        UiButtonAction::RebuildGlobalUniverse => match SysRng.try_next_u64() {
            Ok(world_seed) => match global_universe {
                Some(universe) => actions.push_local(GameAction::RebuildGlobalUniverse {
                    world_seed,
                    settings: universe.settings(),
                }),
                None => error!("cannot rebuild global universe: resource not installed"),
            },
            Err(error) => error!("could not draw random universe seed: {error}"),
        },
        UiButtonAction::ToggleNavigator => {
            chrome.navigator_open = !chrome.navigator_open;
        }
        UiButtonAction::ToggleHelp => {
            chrome.help_open = !chrome.help_open;
        }
        UiButtonAction::ToggleMinorMoons => {
            chrome.show_minor_moons = !chrome.show_minor_moons;
        }
    }
}
