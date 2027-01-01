use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    IndicatorEntry, IndicatorScratch, IndicatorSubject, NAME_INDICATOR_FADE_SECONDS,
    NAME_INDICATOR_HEIGHT_PX, PanelSurfaceMaterial,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn update_or_spawn_label(
    commands: &mut Commands,
    label_nodes: &mut Query<(&mut Node, &mut Text, &mut TextColor)>,
    materials: &mut Assets<PanelSurfaceMaterial>,
    entries: &mut HashMap<IndicatorSubject, IndicatorEntry>,
    subject: IndicatorSubject,
    name: &str,
    position: Vec2,
    width: f32,
    active: bool,
    ui_camera: Entity,
    delta_secs: f32,
) {
    let fade_step = (delta_secs.max(0.0) / NAME_INDICATOR_FADE_SECONDS).min(1.0);
    if let Some(entry) = entries.get_mut(&subject) {
        entry.seen = true;
        entry.alpha = (entry.alpha + fade_step).min(1.0);
        if let Some(mut material) = materials.get_mut(&entry.material) {
            material.set_name_indicator_state(active, entry.alpha);
        }
        if let Ok((mut node, mut text, mut text_color)) = label_nodes.get_mut(entry.entity) {
            set_label_layout(&mut node, position, width);
            if text.0.as_str() != name {
                text.0 = name.to_owned();
            }
            text_color.0 = label_text_color(active, entry.alpha);
        }
        entry.active = active;
        entry.position = position;
        return;
    }

    let alpha = fade_step;
    let material = materials.add(PanelSurfaceMaterial::name_indicator(active, alpha));
    let mut node = Node {
        position_type: PositionType::Absolute,
        align_items: AlignItems::Center,
        padding: UiRect::horizontal(px(10.0)),
        ..default()
    };
    set_label_layout(&mut node, position, width);
    let entity = commands
        .spawn((
            Name::new(format!("I1 name indicator for {subject:?}")),
            node,
            Text::new(name),
            TextFont::from_font_size(11.0),
            TextLayout::no_wrap(),
            TextColor(label_text_color(active, alpha)),
            MaterialNode(material.clone()),
            UiTargetCamera(ui_camera),
            GlobalZIndex(-1),
        ))
        .id();
    entries.insert(
        subject,
        IndicatorEntry {
            entity,
            material,
            alpha,
            active,
            position,
            seen: true,
        },
    );
}

fn set_label_layout(node: &mut Node, position: Vec2, width: f32) {
    node.position_type = PositionType::Absolute;
    node.left = px(position.x);
    node.top = px(position.y);
    node.width = px(width);
    node.height = px(NAME_INDICATOR_HEIGHT_PX);
}

fn label_text_color(active: bool, alpha: f32) -> Color {
    if active {
        Color::srgba(0.53, 0.86, 0.2, alpha)
    } else {
        Color::srgba(0.95, 0.89, 0.78, alpha)
    }
}

pub(super) fn fade_unseen_labels(
    commands: &mut Commands,
    label_nodes: &mut Query<(&mut Node, &mut Text, &mut TextColor)>,
    materials: &mut Assets<PanelSurfaceMaterial>,
    scratch: &mut IndicatorScratch,
    delta_secs: f32,
) {
    let fade_step = (delta_secs.max(0.0) / NAME_INDICATOR_FADE_SECONDS).min(1.0);
    scratch.removals.clear();
    for (subject, entry) in &mut scratch.entries {
        if entry.seen {
            continue;
        }
        entry.alpha = (entry.alpha - fade_step).max(0.0);
        if let Some(mut material) = materials.get_mut(&entry.material) {
            material.set_name_indicator_state(entry.active, entry.alpha);
        }
        if let Ok((_, _, mut text_color)) = label_nodes.get_mut(entry.entity) {
            text_color.0 = label_text_color(entry.active, entry.alpha);
        }
        if entry.alpha == 0.0 {
            commands.entity(entry.entity).despawn();
            materials.remove(entry.material.id());
            scratch.removals.push(*subject);
        }
    }
    for subject in scratch.removals.drain(..) {
        scratch.entries.remove(&subject);
    }
}
