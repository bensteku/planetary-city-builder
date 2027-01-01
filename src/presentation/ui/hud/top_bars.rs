use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

use super::{
    ClockStatusDot, LocationSubtitleText, LocationTitleText, MissionClockText, NavigatorToggleText,
    NextBodyButtonNode, OverviewButtonNode, PauseButtonText, RateButtonText, spawn_pill_button,
    spawn_vertical_divider,
};
use crate::presentation::{
    actions::PresentationViewMode,
    ui::{
        interactions::{UiButtonAction, UiButtonTone, UiPointerBlockingPanel, interactive_bundle},
        panel_surface::PanelSurfaceMaterial,
        theme::{HUD_MARGIN_PX, TOP_BAR_HEIGHT_PX, UiPalette, Z_HUD_BARS},
    },
};

pub(super) fn spawn_top_left_bar(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD top-left navigation bar"),
            UiPointerBlockingPanel,
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            GlobalZIndex(Z_HUD_BARS),
            UiTargetCamera(ui_camera),
            Node {
                position_type: PositionType::Absolute,
                left: px(HUD_MARGIN_PX),
                top: px(HUD_MARGIN_PX),
                height: px(TOP_BAR_HEIGHT_PX),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(10.0),
                padding: UiRect::axes(px(12.0), px(6.0)),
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
                MaterialNode(materials.add(PanelSurfaceMaterial::hud_pill(palette))),
            ));

            bar.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(4.0),
                ..default()
            })
            .with_children(|group| {
                spawn_pill_button(
                    group,
                    "GALAXY",
                    UiButtonAction::SetViewMode(PresentationViewMode::Interstellar),
                    UiButtonTone::Standard,
                    palette,
                );
                spawn_pill_button(
                    group,
                    "SYSTEM",
                    UiButtonAction::SetViewMode(PresentationViewMode::System),
                    UiButtonTone::Standard,
                    palette,
                );
            });

            spawn_vertical_divider(bar, palette);

            bar.spawn(Node {
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(1.0),
                ..default()
            })
            .with_children(|loc| {
                loc.spawn((
                    LocationTitleText,
                    Text::new("INTERSTELLAR SECTOR"),
                    TextFont::from_font_size(12.5),
                    TextColor(palette.text_primary),
                ));
                loc.spawn((
                    LocationSubtitleText,
                    Text::new("32 SYSTEMS"),
                    TextFont::from_font_size(9.5),
                    TextColor(palette.text_secondary),
                ));
            });

            spawn_vertical_divider(bar, palette);

            bar.spawn((
                interactive_bundle(UiButtonAction::ToggleNavigator, UiButtonTone::Standard),
                Node {
                    padding: UiRect::axes(px(10.0), px(5.0)),
                    border: UiRect::all(px(1.0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.surface_recessed),
                BorderColor::all(palette.border_subtle),
            ))
            .with_children(|btn| {
                btn.spawn((
                    NavigatorToggleText,
                    Text::new("CATALOG"),
                    TextFont::from_font_size(10.5),
                    TextColor(palette.text_primary),
                ));
            });

            bar.spawn((
                OverviewButtonNode,
                interactive_bundle(
                    UiButtonAction::ReturnToOverview,
                    UiButtonTone::PrimaryAccent,
                ),
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(9.0), px(5.0)),
                    border: UiRect::all(px(1.0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.accent_orange_surface),
                BorderColor::all(palette.border_accent),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new("OVERVIEW"),
                    TextFont::from_font_size(10.5),
                    TextColor(palette.text_primary),
                ));
            });

            bar.spawn((
                NextBodyButtonNode,
                interactive_bundle(
                    UiButtonAction::CycleMajorBodyLookTarget,
                    UiButtonTone::Standard,
                ),
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(9.0), px(5.0)),
                    border: UiRect::all(px(1.0)),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.surface_recessed),
                BorderColor::all(palette.border_subtle),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new("NEXT BODY"),
                    TextFont::from_font_size(10.5),
                    TextColor(palette.text_secondary),
                ));
            });
        });
}

pub(super) fn spawn_top_right_bar(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD top-right simulation clock bar"),
            UiPointerBlockingPanel,
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            GlobalZIndex(Z_HUD_BARS),
            UiTargetCamera(ui_camera),
            Node {
                position_type: PositionType::Absolute,
                right: px(HUD_MARGIN_PX),
                top: px(HUD_MARGIN_PX),
                height: px(TOP_BAR_HEIGHT_PX),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(8.0),
                padding: UiRect::axes(px(12.0), px(6.0)),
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
                MaterialNode(materials.add(PanelSurfaceMaterial::hud_pill(palette))),
            ));

            bar.spawn((
                ClockStatusDot,
                Node {
                    width: px(7.0),
                    height: px(7.0),
                    border_radius: BorderRadius::all(px(4.0)),
                    ..default()
                },
                BackgroundColor(palette.active_green),
            ));

            bar.spawn((
                MissionClockText,
                Text::new("T+ 00:00:00"),
                TextFont::from_font_size(13.5),
                TextColor(palette.text_primary),
            ));

            spawn_vertical_divider(bar, palette);

            bar.spawn((
                interactive_bundle(UiButtonAction::TogglePause, UiButtonTone::Standard),
                Node {
                    padding: UiRect::axes(px(9.0), px(5.0)),
                    border: UiRect::all(px(1.0)),
                    min_width: px(54.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.surface_recessed),
                BorderColor::all(palette.border_subtle),
            ))
            .with_children(|btn| {
                btn.spawn((
                    PauseButtonText,
                    Text::new("PAUSE"),
                    TextFont::from_font_size(10.0),
                    TextColor(palette.text_primary),
                ));
            });

            bar.spawn((
                interactive_bundle(UiButtonAction::CycleSimulationSpeed, UiButtonTone::Standard),
                Node {
                    padding: UiRect::axes(px(9.0), px(5.0)),
                    border: UiRect::all(px(1.0)),
                    min_width: px(56.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.active_green_surface),
                BorderColor::all(palette.active_green_border),
            ))
            .with_children(|btn| {
                btn.spawn((
                    RateButtonText,
                    Text::new("1 s/s"),
                    TextFont::from_font_size(10.5),
                    TextColor(palette.active_green),
                ));
            });

            bar.spawn((
                interactive_bundle(UiButtonAction::ToggleHelp, UiButtonTone::Standard),
                Node {
                    width: px(26.0),
                    height: px(26.0),
                    border: UiRect::all(px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(palette.surface_recessed),
                BorderColor::all(palette.border_subtle),
            ))
            .with_children(|btn| {
                btn.spawn((
                    Text::new("?"),
                    TextFont::from_font_size(12.0),
                    TextColor(palette.accent_orange),
                ));
            });
        });
}
