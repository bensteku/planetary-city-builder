use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

use super::{
    interactions::{UiButtonAction, UiButtonTone, UiPointerBlockingPanel, interactive_bundle},
    panel_surface::PanelSurfaceMaterial,
    theme::{HUD_MARGIN_PX, TOP_BAR_HEIGHT_PX, UiPalette, Z_MODAL},
};

#[derive(Component)]
pub(super) struct HelpModalRoot;

const SHORTCUT_ROWS: [(&str, &str); 14] = [
    ("Left Drag", "Orbit camera"),
    ("Right Drag", "Pan camera"),
    ("Mouse Wheel", "Zoom / cross interstellar threshold"),
    ("Left Click", "Select or focus body / system"),
    ("M", "Animate between Galaxy and System view"),
    ("Esc", "Return to overview or clear selection"),
    ("Space", "Pause / resume simulation clock"),
    ("T", "Cycle simulation speed preset"),
    ("S", "Cycle display scale mode"),
    ("U", "Cycle orbit & indicator visibility"),
    ("H", "Toggle potential-habitability overlay"),
    ("I", "Aim camera at next star or major planet"),
    ("J", "Reroll focused minor moon appearance"),
    ("R / G", "Generate new system / rebuild universe"),
];

pub(super) fn spawn_help_modal(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD controls reference modal"),
            HelpModalRoot,
            UiPointerBlockingPanel,
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            GlobalZIndex(Z_MODAL),
            UiTargetCamera(ui_camera),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                right: px(HUD_MARGIN_PX),
                top: px(HUD_MARGIN_PX + TOP_BAR_HEIGHT_PX + 10.0),
                width: px(344.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(10.0),
                padding: UiRect::all(px(16.0)),
                ..default()
            },
        ))
        .with_children(|modal| {
            modal.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0.0),
                    right: px(0.0),
                    top: px(0.0),
                    bottom: px(0.0),
                    ..default()
                },
                MaterialNode(materials.add(PanelSurfaceMaterial::card(palette))),
            ));

            modal
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        Text::new("CONTROLS & SHORTCUTS"),
                        TextFont::from_font_size(12.0),
                        TextColor(palette.accent_orange),
                    ));
                    header
                        .spawn((
                            interactive_bundle(UiButtonAction::ToggleHelp, UiButtonTone::Subtle),
                            Node {
                                padding: UiRect::axes(px(7.0), px(2.0)),
                                border: UiRect::all(px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                        ))
                        .with_children(|close| {
                            close.spawn((
                                Text::new("CLOSE"),
                                TextFont::from_font_size(10.0),
                                TextColor(palette.text_secondary),
                            ));
                        });
                });

            modal
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5.0),
                    ..default()
                })
                .with_children(|rows| {
                    for (key, desc) in SHORTCUT_ROWS {
                        rows.spawn(Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: px(10.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Node {
                                    padding: UiRect::axes(px(6.0), px(2.0)),
                                    border: UiRect::all(px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(palette.surface_recessed),
                                BorderColor::all(palette.border_subtle),
                            ))
                            .with_children(|badge| {
                                badge.spawn((
                                    Text::new(key),
                                    TextFont::from_font_size(10.0),
                                    TextColor(palette.accent_orange),
                                ));
                            });
                            row.spawn((
                                Text::new(desc),
                                TextFont::from_font_size(10.5),
                                TextColor(palette.text_primary),
                            ));
                        });
                    }
                });
        });
}
