mod name_indicators;
mod panel_surface;

#[cfg(feature = "dev-control")]
pub(super) use name_indicators::IndicatorSubject;
pub(super) use name_indicators::{NameIndicatorState, update_name_indicators};

use super::navigation::NavigationState;
use crate::universe::{BodyId, SandboxClock};
use bevy::{
    camera::{CameraOutputMode, visibility::RenderLayers},
    prelude::*,
    render::render_resource::BlendState,
};

pub(super) use panel_surface::PanelSurfaceMaterial;

const UI_CAMERA_ORDER: isize = 4;
pub(super) const BOTTOM_BAR_HEIGHT: f32 = 58.0;
pub(super) const ORANGE: Color = Color::srgb(0.94, 0.34, 0.08);
const ORANGE_TAB: Color = Color::srgba(0.25, 0.055, 0.012, 0.78);
const GREEN_DIM: Color = Color::srgba(0.26, 0.44, 0.08, 0.82);
const GREEN_TAB: Color = Color::srgba(0.07, 0.17, 0.015, 0.76);
pub(super) const PRIMARY_TEXT: Color = Color::srgb(0.95, 0.89, 0.78);
const SECONDARY_TEXT: Color = Color::srgb(0.72, 0.59, 0.43);
pub(super) const ACTIVE_GREEN: Color = Color::srgb(0.53, 0.86, 0.2);
const RATE_PLATE_COLOR: Color = Color::srgba(0.12, 0.25, 0.025, 0.68);

#[derive(Component)]
pub(super) struct SolTimeText;

#[derive(Component)]
pub(super) struct SelectedBodyText;

#[derive(Component)]
pub(super) struct TimeProgressionText;

#[derive(Default)]
pub(super) struct BottomBarTextCache {
    displayed_elapsed_second: Option<f64>,
    selected_body: Option<Option<BodyId>>,
    time_progression: Option<(f64, bool)>,
}

pub(super) fn spawn_bottom_bar(
    mut commands: Commands,
    mut materials: ResMut<Assets<PanelSurfaceMaterial>>,
) {
    let ui_camera = commands
        .spawn((
            Name::new("I1 UI camera"),
            name_indicators::I1UiCamera,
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

    commands
        .spawn((
            Name::new("I1 bottom bar"),
            GlobalZIndex(10),
            UiTargetCamera(ui_camera),
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                right: px(0.0),
                bottom: px(0.0),
                height: px(BOTTOM_BAR_HEIGHT),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(18.0)),
                ..default()
            },
        ))
        .with_children(|bar| {
            bar.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0.0),
                    right: px(0.0),
                    top: px(0.0),
                    bottom: px(0.0),
                    ..default()
                },
                MaterialNode(materials.add(PanelSurfaceMaterial::default())),
            ));

            spawn_time_panel(bar);

            bar.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50.0),
                    top: px(10.0),
                    width: px(1.0),
                    height: px(38.0),
                    ..default()
                },
                BackgroundColor(ORANGE),
                UiTransform::from_rotation(Rot2::degrees(8.0)),
            ));

            spawn_selected_body_panel(bar);
        });
}

fn spawn_time_panel(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((Node {
            width: percent(50.0),
            height: percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(12.0),
            padding: UiRect::horizontal(px(4.0)),
            ..default()
        },))
        .with_children(|panel| {
            panel.spawn((
                Node {
                    width: px(3.0),
                    height: px(36.0),
                    ..default()
                },
                BackgroundColor(ORANGE),
            ));

            panel
                .spawn((Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    row_gap: px(2.0),
                    ..default()
                },))
                .with_children(|content| {
                    content
                        .spawn((Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        },))
                        .with_children(|header| {
                            spawn_status_tab(header, "SOL TIME", ORANGE, ORANGE_TAB);
                            header
                                .spawn((Node {
                                    flex_direction: FlexDirection::Row,
                                    align_items: AlignItems::Center,
                                    column_gap: px(5.0),
                                    ..default()
                                },))
                                .with_children(|rate| {
                                    rate.spawn((
                                        Text::new("RATE"),
                                        TextFont::from_font_size(8.0),
                                        TextColor(SECONDARY_TEXT),
                                    ));
                                    rate.spawn((
                                        Node {
                                            padding: UiRect::axes(px(5.0), px(1.0)),
                                            border: UiRect::all(px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(RATE_PLATE_COLOR),
                                        BorderColor::all(GREEN_DIM),
                                    ))
                                    .with_children(|badge| {
                                        badge.spawn((
                                            TimeProgressionText,
                                            Text::new("1x"),
                                            TextFont::from_font_size(9.0),
                                            TextColor(ACTIVE_GREEN),
                                        ));
                                    });
                                });
                        });

                    content.spawn((
                        SolTimeText,
                        Text::new("T+ 00:00:00"),
                        TextFont::from_font_size(17.0),
                        TextColor(PRIMARY_TEXT),
                    ));
                });
        });
}

fn spawn_selected_body_panel(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn((Node {
            width: percent(50.0),
            height: percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            column_gap: px(12.0),
            padding: UiRect::horizontal(px(4.0)),
            ..default()
        },))
        .with_children(|panel| {
            panel
                .spawn((Node {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    justify_content: JustifyContent::Center,
                    row_gap: px(2.0),
                    ..default()
                },))
                .with_children(|content| {
                    spawn_status_tab(content, "SELECTED BODY", ACTIVE_GREEN, GREEN_TAB);
                    content.spawn((
                        SelectedBodyText,
                        Text::new("NO BODY SELECTED"),
                        TextFont::from_font_size(17.0),
                        TextColor(PRIMARY_TEXT),
                    ));
                });

            panel.spawn((
                Node {
                    width: px(3.0),
                    height: px(36.0),
                    ..default()
                },
                BackgroundColor(ACTIVE_GREEN),
            ));
        });
}

fn spawn_status_tab(parent: &mut ChildSpawnerCommands, label: &str, accent: Color, surface: Color) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(7.0), px(1.0)),
                border: UiRect::bottom(px(1.5)),
                ..default()
            },
            BackgroundColor(surface),
            BorderColor::all(accent),
        ))
        .with_children(|tab| {
            tab.spawn((
                Text::new(label),
                TextFont::from_font_size(10.0),
                TextColor(accent),
            ));
        });
}

pub(super) fn update_bottom_bar(
    clock: Res<SandboxClock>,
    navigation: Res<NavigationState>,
    sol_time_text: Single<
        &mut Text,
        (
            With<SolTimeText>,
            Without<SelectedBodyText>,
            Without<TimeProgressionText>,
        ),
    >,
    selected_body_text: Single<
        &mut Text,
        (
            With<SelectedBodyText>,
            Without<SolTimeText>,
            Without<TimeProgressionText>,
        ),
    >,
    time_progression_text: Single<
        (&mut Text, &mut TextColor),
        (
            With<TimeProgressionText>,
            Without<SolTimeText>,
            Without<SelectedBodyText>,
        ),
    >,
    mut cache: Local<BottomBarTextCache>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    let displayed_elapsed_second = elapsed_seconds.floor();
    if cache.displayed_elapsed_second != Some(displayed_elapsed_second) {
        sol_time_text.into_inner().0 = format_sol_time(elapsed_seconds);
        cache.displayed_elapsed_second = Some(displayed_elapsed_second);
    }

    if cache.selected_body != Some(navigation.selected_body) {
        let label = navigation.selected_body.map_or_else(
            || "NO BODY SELECTED".to_owned(),
            |body_id| body_id.to_string(),
        );
        selected_body_text.into_inner().0 = label;
        cache.selected_body = Some(navigation.selected_body);
    }

    let time_progression = (clock.time_scale(), clock.is_paused());
    if cache.time_progression != Some(time_progression) {
        let (mut text, mut text_color) = time_progression_text.into_inner();
        text.0 = format_time_progression(time_progression.0, time_progression.1);
        text_color.0 = if time_progression.1 || time_progression.0 == 0.0 {
            SECONDARY_TEXT
        } else {
            ACTIVE_GREEN
        };
        cache.time_progression = Some(time_progression);
    }
}

fn format_time_progression(time_scale: f64, paused: bool) -> String {
    if paused {
        return "PAUSED".to_owned();
    }

    if time_scale.fract() == 0.0 {
        format!("{time_scale:.0}x")
    } else {
        format!("{time_scale:.2}x")
    }
}

fn format_sol_time(elapsed_seconds: f64) -> String {
    if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
        return "T+ --".to_owned();
    }

    if elapsed_seconds >= u64::MAX as f64 {
        return format!("T+ {elapsed_seconds:.3e} s");
    }

    let whole_seconds = elapsed_seconds.floor() as u64;
    let days = whole_seconds / 86_400;
    let hours = (whole_seconds % 86_400) / 3_600;
    let minutes = (whole_seconds % 3_600) / 60;
    let seconds = whole_seconds % 60;
    if days > 0 {
        format!("T+ {days}d {hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("T+ {hours:02}:{minutes:02}:{seconds:02}")
    }
}
