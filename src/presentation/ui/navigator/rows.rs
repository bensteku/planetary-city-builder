use bevy::prelude::*;

use crate::presentation::{
    scene::PresentationState,
    ui::{
        formatting::format_body_classification,
        interactions::{UiButtonAction, UiButtonTone, interactive_bundle},
        theme::{UiPalette, body_kind_color},
    },
};
use crate::universe::{BodyKind, BodyRecord, ColonyNetworkState, GlobalUniverse};

pub(super) fn spawn_catalog_rows(
    commands: &mut Commands,
    container: Entity,
    global_universe: Option<&GlobalUniverse>,
    palette: &UiPalette,
) -> usize {
    let Some(universe) = global_universe else {
        return 0;
    };
    let mut count = 0;
    commands.entity(container).with_children(|list| {
        for record in universe.systems() {
            let system = record.system();
            let primary = system.bodies.iter().find(|b| b.kind.is_system_center());
            let primary_kind = primary.map_or(BodyKind::Star, |b| b.kind);
            let primary_desc = primary
                .map(format_body_classification)
                .unwrap_or_else(|| "UNKNOWN".to_owned());
            let planets = system
                .bodies
                .iter()
                .filter(|b| matches!(b.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
                .count();
            let subtitle = format!("{primary_desc}  |  {planets}P");
            spawn_navigator_row(
                list,
                &system.name,
                &subtitle,
                body_kind_color(primary_kind),
                0.0,
                UiButtonAction::SelectSystem(system.id),
                palette,
            );
            count += 1;
        }
    });
    count
}

pub(super) fn spawn_body_rows(
    commands: &mut Commands,
    container: Entity,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    colony_network: &ColonyNetworkState,
    show_minor_moons: bool,
    palette: &UiPalette,
) -> usize {
    let mut count = 0;
    commands.entity(container).with_children(|list| {
        for body in &presentation.bodies {
            if body.kind == BodyKind::MinorMoon && !show_minor_moons {
                continue;
            }
            let Ok(record) = body_records.get(body.domain_entity) else {
                continue;
            };
            let indent_px = match body.kind {
                BodyKind::RockyMoon | BodyKind::IcyMoon => 14.0,
                BodyKind::MinorMoon => 22.0,
                _ => 0.0,
            };
            let subtitle = if colony_network.colony_on_body(body.body_id).is_some() {
                format!("COLONY  |  {}", format_body_classification(record))
            } else {
                format_body_classification(record)
            };
            spawn_navigator_row(
                list,
                &record.name,
                &subtitle,
                body_kind_color(body.kind),
                indent_px,
                UiButtonAction::FocusBody(body.body_id),
                palette,
            );
            count += 1;
        }
    });
    count
}

fn spawn_navigator_row(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    subtitle: &str,
    dot_color: Color,
    indent_px: f32,
    action: UiButtonAction,
    palette: &UiPalette,
) {
    parent
        .spawn((
            interactive_bundle(action, UiButtonTone::ListRow),
            Node {
                width: percent(100.0),
                min_height: px(30.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8.0),
                padding: UiRect {
                    left: px(8.0 + indent_px),
                    right: px(8.0),
                    top: px(4.0),
                    bottom: px(4.0),
                },
                border: UiRect::all(px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.028, 0.022, 0.55)),
            BorderColor::all(Color::srgba(0.88, 0.44, 0.18, 0.12)),
        ))
        .with_children(|row| {
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(7.0),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Node {
                        width: px(7.0),
                        height: px(7.0),
                        border_radius: BorderRadius::all(px(4.0)),
                        ..default()
                    },
                    BackgroundColor(dot_color),
                ));
                left.spawn((
                    Text::new(title),
                    TextFont::from_font_size(11.0),
                    TextColor(palette.text_primary),
                ));
            });

            row.spawn((
                Text::new(subtitle),
                TextFont::from_font_size(9.0),
                TextColor(palette.text_secondary),
            ));
        });
}
