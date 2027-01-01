mod bottom_dock;
mod top_bars;

use bevy::{
    camera::{CameraOutputMode, visibility::RenderLayers},
    ecs::system::SystemParam,
    prelude::*,
    render::render_resource::BlendState,
};

use super::{
    formatting::{format_mission_time, format_simulation_rate},
    help_modal::{HelpModalRoot, spawn_help_modal},
    interactions::{UiButton, UiButtonAction, UiButtonTone, UiChromeState, interactive_bundle},
    name_indicators::I1UiCamera,
    panel_surface::PanelSurfaceMaterial,
    theme::UiPalette,
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    actions::PresentationViewMode,
    navigation::{NavigationMode, NavigationState},
    scene::{HabitabilityOverlayState, InterstellarViewState, UiOverlayMode, UiOverlayState},
};
use crate::universe::{ColonyNetworkState, GeneratedSystemMetadata, GlobalUniverse, SandboxClock};

const UI_CAMERA_ORDER: isize = 4;

#[derive(Component)]
pub(super) struct MissionClockText;

#[derive(Component)]
pub(super) struct ClockStatusDot;

#[derive(Component)]
pub(super) struct PauseButtonText;

#[derive(Component)]
pub(super) struct RateButtonText;

#[derive(Component)]
pub(super) struct LocationTitleText;

#[derive(Component)]
pub(super) struct LocationSubtitleText;

#[derive(Component)]
pub(super) struct NavigatorToggleText;

#[derive(Component)]
pub(super) struct OverviewButtonNode;

#[derive(Component)]
pub(super) struct NextBodyButtonNode;

#[derive(Component)]
pub(super) struct OverlayModeButtonText;

#[derive(Component)]
pub(super) struct HabitabilityButtonNode;

#[derive(Component)]
pub(super) struct GenerateButtonText;

#[derive(Default)]
pub(super) struct HudCache {
    displayed_second: Option<f64>,
    time_rate: Option<(f64, bool)>,
    location_key: Option<(u64, PresentationViewMode, Option<u32>, usize, usize, usize)>,
}

pub(in crate::presentation) fn spawn_ui_root(
    mut commands: Commands,
    palette: Res<UiPalette>,
    mut materials: ResMut<Assets<PanelSurfaceMaterial>>,
) {
    let ui_camera = commands
        .spawn((
            Name::new("I1 UI camera"),
            I1UiCamera,
            Camera2d,
            Camera {
                order: UI_CAMERA_ORDER,
                clear_color: ClearColorConfig::None,
                output_mode: CameraOutputMode::Write {
                    blend_state: Some(BlendState::ALPHA_BLENDING),
                    clear_color: ClearColorConfig::None,
                },
                ..default()
            },
            RenderLayers::none(),
        ))
        .id();

    top_bars::spawn_top_left_bar(&mut commands, ui_camera, &palette, &mut materials);
    top_bars::spawn_top_right_bar(&mut commands, ui_camera, &palette, &mut materials);
    bottom_dock::spawn_bottom_dock(&mut commands, ui_camera, &palette, &mut materials);
    spawn_help_modal(&mut commands, ui_camera, &palette, &mut materials);
    super::navigator::spawn_navigator_drawer(&mut commands, ui_camera, &palette, &mut materials);
    super::inspector::spawn_inspector_panel(&mut commands, ui_camera, &palette, &mut materials);
}

pub(super) fn spawn_pill_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: UiButtonAction,
    tone: UiButtonTone,
    palette: &UiPalette,
) {
    parent
        .spawn((
            interactive_bundle(action, tone),
            Node {
                padding: UiRect::axes(px(9.0), px(5.0)),
                border: UiRect::all(px(1.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(palette.surface_recessed),
            BorderColor::all(palette.border_subtle),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont::from_font_size(10.5),
                TextColor(palette.text_primary),
            ));
        });
}

pub(super) fn spawn_vertical_divider(parent: &mut ChildSpawnerCommands, palette: &UiPalette) {
    parent.spawn((
        Node {
            width: px(1.0),
            height: px(22.0),
            ..default()
        },
        BackgroundColor(palette.border_subtle),
    ));
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::presentation) struct HudUpdateContext<'w, 's> {
    palette: Res<'w, UiPalette>,
    clock: Res<'w, SandboxClock>,
    display_scale: Res<'w, DisplayScale>,
    navigation: Res<'w, NavigationState>,
    view_state: Res<'w, InterstellarViewState>,
    ui_overlays: Res<'w, UiOverlayState>,
    habitability: Res<'w, HabitabilityOverlayState>,
    chrome: Res<'w, UiChromeState>,
    metadata: Res<'w, GeneratedSystemMetadata>,
    colony_network: Res<'w, ColonyNetworkState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    cache: Local<'s, HudCache>,
    clock_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    clock_dot: Single<'w, 's, &'static mut BackgroundColor, With<ClockStatusDot>>,
    pause_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<PauseButtonText>,
            Without<MissionClockText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    rate_text: Single<
        'w,
        's,
        (&'static mut Text, &'static mut TextColor),
        (
            With<RateButtonText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    location_title: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<LocationTitleText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    location_subtitle: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<LocationSubtitleText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    nav_toggle_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<NavigatorToggleText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<OverlayModeButtonText>,
            Without<GenerateButtonText>,
        ),
    >,
    overlay_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<OverlayModeButtonText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<GenerateButtonText>,
        ),
    >,
    generate_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<GenerateButtonText>,
            Without<MissionClockText>,
            Without<PauseButtonText>,
            Without<RateButtonText>,
            Without<LocationTitleText>,
            Without<LocationSubtitleText>,
            Without<NavigatorToggleText>,
            Without<OverlayModeButtonText>,
        ),
    >,
    overview_btn: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<OverviewButtonNode>,
            Without<NextBodyButtonNode>,
            Without<HabitabilityButtonNode>,
            Without<HelpModalRoot>,
        ),
    >,
    next_body_btn: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<NextBodyButtonNode>,
            Without<OverviewButtonNode>,
            Without<HabitabilityButtonNode>,
            Without<HelpModalRoot>,
        ),
    >,
    habitability_btn: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<HabitabilityButtonNode>,
            Without<OverviewButtonNode>,
            Without<NextBodyButtonNode>,
            Without<HelpModalRoot>,
        ),
    >,
    help_modal: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<HelpModalRoot>,
            Without<OverviewButtonNode>,
            Without<NextBodyButtonNode>,
            Without<HabitabilityButtonNode>,
        ),
    >,
    buttons: Query<'w, 's, &'static mut UiButton>,
}

pub(in crate::presentation) fn update_hud(context: HudUpdateContext) {
    let HudUpdateContext {
        palette,
        clock,
        display_scale,
        navigation,
        view_state,
        ui_overlays,
        habitability,
        chrome,
        metadata,
        colony_network,
        global_universe,
        mut cache,
        mut clock_text,
        mut clock_dot,
        mut pause_text,
        mut rate_text,
        mut location_title,
        mut location_subtitle,
        mut nav_toggle_text,
        mut overlay_text,
        mut generate_text,
        mut overview_btn,
        mut next_body_btn,
        mut habitability_btn,
        mut help_modal,
        mut buttons,
    } = context;

    let elapsed = clock.elapsed_seconds();
    let floored = elapsed.floor();
    if cache.displayed_second != Some(floored) {
        clock_text.0 = format_mission_time(elapsed);
        cache.displayed_second = Some(floored);
    }

    let rate_pair = (clock.time_scale(), clock.is_paused());
    if cache.time_rate != Some(rate_pair) {
        let paused = rate_pair.1;
        pause_text.0 = if paused { "PLAY" } else { "PAUSE" }.to_owned();
        rate_text.0.0 = format_simulation_rate(rate_pair.0, paused);
        rate_text.1.0 = if paused {
            palette.warning_amber
        } else {
            palette.active_green
        };
        clock_dot.0 = if paused {
            palette.warning_amber
        } else {
            palette.active_green
        };
        cache.time_rate = Some(rate_pair);
    }

    let is_interstellar = view_state.is_interstellar();
    let transition_pct = view_state
        .source_blend_progress()
        .map(|p| (p * 100.0).round() as u32);
    let catalog_count = global_universe.as_ref().map_or(1, |u| u.system_count());
    let colony_count = colony_network.colonies_in_system(metadata.id).count();
    let rocket_count = colony_network.rockets_in_system(metadata.id).count();
    let loc_key = (
        metadata.id.0,
        view_state.mode(),
        transition_pct,
        catalog_count,
        colony_count,
        rocket_count,
    );
    if cache.location_key != Some(loc_key) {
        if let Some(pct) = transition_pct {
            location_title.0 = format!("TRANSIT  {pct}%");
            location_subtitle.0 = metadata.name.to_uppercase();
        } else if is_interstellar {
            location_title.0 = "INTERSTELLAR SECTOR".to_owned();
            location_subtitle.0 = format!("{catalog_count} CATALOGED SYSTEMS");
        } else {
            location_title.0 = metadata.name.to_uppercase();
            location_subtitle.0 = format!("{colony_count} COLONIES  |  {rocket_count} ROCKETS");
        }
        nav_toggle_text.0 = if is_interstellar { "CATALOG" } else { "BODIES" }.to_owned();
        generate_text.0 = if is_interstellar {
            "NEW UNIVERSE"
        } else {
            "NEW SYSTEM"
        }
        .to_owned();
        cache.location_key = Some(loc_key);
    }

    let show_overview = !is_interstellar && navigation.mode != NavigationMode::Overview;
    overview_btn.display = if show_overview {
        Display::Flex
    } else {
        Display::None
    };
    next_body_btn.display = if !is_interstellar {
        Display::Flex
    } else {
        Display::None
    };
    habitability_btn.display = if !is_interstellar {
        Display::Flex
    } else {
        Display::None
    };
    help_modal.display = if chrome.help_open {
        Display::Flex
    } else {
        Display::None
    };

    let overlay_label = match ui_overlays.mode {
        UiOverlayMode::AllIndicators => "ORBITS: ALL",
        UiOverlayMode::WithoutMinorMoonOrbits => "ORBITS: MAJOR",
        UiOverlayMode::Hidden => "ORBITS: OFF",
    };
    if overlay_text.0 != overlay_label {
        overlay_text.0 = overlay_label.to_owned();
    }

    let preferred_scale = display_scale.preferred_mode();
    let hab_enabled = habitability.is_enabled();

    for mut button in &mut buttons {
        match button.action {
            UiButtonAction::SetViewMode(mode) => {
                button.active = view_state.mode() == mode;
            }
            UiButtonAction::SetScaleMode(mode) => {
                button.active = preferred_scale == mode;
                button.disabled = is_interstellar && mode != ScaleMode::Adaptive;
            }
            UiButtonAction::CycleOverlayMode => {
                button.active = ui_overlays.mode != UiOverlayMode::Hidden;
            }
            UiButtonAction::ToggleHabitability => {
                button.active = hab_enabled;
            }
            UiButtonAction::TogglePause => {
                button.active = clock.is_paused();
            }
            UiButtonAction::ToggleNavigator => {
                button.active = chrome.navigator_open;
            }
            UiButtonAction::ToggleHelp => {
                button.active = chrome.help_open;
            }
            UiButtonAction::RegenerateSystem | UiButtonAction::RebuildGlobalUniverse => {
                button.action = if is_interstellar {
                    UiButtonAction::RebuildGlobalUniverse
                } else {
                    UiButtonAction::RegenerateSystem
                };
            }
            _ => {}
        }
    }
}
