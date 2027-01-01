use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

use super::{
    GenerateButtonText, HabitabilityButtonNode, OverlayModeButtonText, spawn_pill_button,
    spawn_vertical_divider,
};
use crate::presentation::{
    ScaleMode,
    ui::{
        interactions::{UiButtonAction, UiButtonTone, UiPointerBlockingPanel, interactive_bundle},
        panel_surface::PanelSurfaceMaterial,
        theme::{BOTTOM_DOCK_HEIGHT_PX, HUD_MARGIN_PX, UiPalette, Z_HUD_BARS},
    },
};

pub(super) fn spawn_bottom_dock(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD bottom command dock container"),
            GlobalZIndex(Z_HUD_BARS),
            UiTargetCamera(ui_camera),
            Node {
                position_type: PositionType::Absolute,
                left: px(0.0),
                right: px(0.0),
                bottom: px(HUD_MARGIN_PX),
                height: px(BOTTOM_DOCK_HEIGHT_PX),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|wrapper| {
            wrapper
                .spawn((
                    Name::new("HUD bottom command dock"),
                    UiPointerBlockingPanel,
                    RelativeCursorPosition::default(),
                    FocusPolicy::Block,
                    Node {
                        height: px(BOTTOM_DOCK_HEIGHT_PX),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(10.0),
                        padding: UiRect::axes(px(16.0), px(6.0)),
                        ..default()
                    },
                ))
                .with_children(|dock| {
                    dock.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0.0),
                            right: px(0.0),
                            top: px(0.0),
                            bottom: px(0.0),
                            ..default()
                        },
                        MaterialNode(materials.add(PanelSurfaceMaterial::dock(palette))),
                    ));

                    dock.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(4.0),
                        ..default()
                    })
                    .with_children(|scale| {
                        scale.spawn((
                            Text::new("SCALE"),
                            TextFont::from_font_size(9.5),
                            TextColor(palette.text_muted),
                            Node {
                                margin: UiRect::right(px(4.0)),
                                ..default()
                            },
                        ));
                        spawn_pill_button(
                            scale,
                            "ADAPTIVE",
                            UiButtonAction::SetScaleMode(ScaleMode::Adaptive),
                            UiButtonTone::Standard,
                            palette,
                        );
                        spawn_pill_button(
                            scale,
                            "PRESENTATION",
                            UiButtonAction::SetScaleMode(ScaleMode::Presentation),
                            UiButtonTone::Standard,
                            palette,
                        );
                        spawn_pill_button(
                            scale,
                            "PHYSICAL",
                            UiButtonAction::SetScaleMode(ScaleMode::Physical),
                            UiButtonTone::Standard,
                            palette,
                        );
                    });

                    spawn_vertical_divider(dock, palette);

                    dock.spawn((
                        interactive_bundle(
                            UiButtonAction::CycleOverlayMode,
                            UiButtonTone::Standard,
                        ),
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
                            OverlayModeButtonText,
                            Text::new("ORBITS: MAJOR"),
                            TextFont::from_font_size(10.5),
                            TextColor(palette.text_primary),
                        ));
                    });

                    dock.spawn((
                        HabitabilityButtonNode,
                        interactive_bundle(
                            UiButtonAction::ToggleHabitability,
                            UiButtonTone::Standard,
                        ),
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
                            Text::new("HABITABILITY"),
                            TextFont::from_font_size(10.5),
                            TextColor(palette.text_primary),
                        ));
                    });

                    spawn_vertical_divider(dock, palette);

                    dock.spawn((
                        interactive_bundle(
                            UiButtonAction::RebuildGlobalUniverse,
                            UiButtonTone::PrimaryAccent,
                        ),
                        Node {
                            padding: UiRect::axes(px(10.0), px(5.0)),
                            border: UiRect::all(px(1.0)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(palette.accent_orange_surface),
                        BorderColor::all(palette.border_accent),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            GenerateButtonText,
                            Text::new("NEW UNIVERSE"),
                            TextFont::from_font_size(10.5),
                            TextColor(palette.text_primary),
                        ));
                    });
                });
        });
}
