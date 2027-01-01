mod layout;

use std::collections::{HashMap, HashSet};

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
    window::PrimaryWindow,
};

use super::{
    interactions::{UiButton, UiButtonAction, UiButtonTone},
    panel_surface::PanelSurfaceMaterial,
    theme::{
        BOTTOM_DOCK_HEIGHT_PX, HUD_MARGIN_PX, TOP_BAR_HEIGHT_PX, UiPalette, Z_NAME_INDICATORS,
    },
};
use crate::presentation::{
    navigation::NavigationState,
    scene::{InterstellarViewState, PresentationState, SystemCamera, SystemMarker, UiOverlayState},
};
use crate::universe::{BodyId, BodyRecord, GlobalUniverse, SystemId};

const MAX_VISIBLE_INDICATORS: usize = 48;
const FADE_DURATION_SECONDS: f32 = 0.22;
const VIEWPORT_MARGIN_PX: f32 = 12.0;

#[derive(Component)]
pub(super) struct I1UiCamera;

#[derive(Component)]
struct NameIndicatorNode;

#[derive(Component)]
struct NameIndicatorText;

#[derive(Component)]
struct NameIndicatorSurface;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum IndicatorSubject {
    System(SystemId),
    Body(BodyId),
}

#[derive(Clone, Debug)]
pub(crate) struct TrackedIndicator {
    pub(crate) subject: IndicatorSubject,
    pub(crate) label: String,
    pub(crate) position_logical_px: Vec2,
    pub(crate) size_logical_px: Vec2,
    pub(crate) opacity: f32,
    pub(crate) selected: bool,
    dot_color: Color,
    entity: Option<Entity>,
    surface_material: Option<Handle<PanelSurfaceMaterial>>,
    text_entity: Option<Entity>,
}

#[derive(Resource, Default)]
pub(crate) struct NameIndicatorState {
    entries: HashMap<IndicatorSubject, TrackedIndicator>,
    ordered_visible: Vec<IndicatorSubject>,
}

impl NameIndicatorState {
    pub(super) fn contains(&self, subject: IndicatorSubject) -> bool {
        self.entries.contains_key(&subject)
    }

    #[cfg(feature = "dev-control")]
    pub(crate) fn visible_indicators(&self) -> impl Iterator<Item = &TrackedIndicator> {
        self.ordered_visible
            .iter()
            .filter_map(|subject| self.entries.get(subject))
            .filter(|entry| entry.opacity > 0.001)
    }
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::presentation) struct NameIndicatorContext<'w, 's> {
    commands: Commands<'w, 's>,
    time: Res<'w, Time<Real>>,
    palette: Res<'w, UiPalette>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Single<
        'w,
        's,
        (
            &'static Camera,
            &'static GlobalTransform,
            &'static Projection,
        ),
        With<SystemCamera>,
    >,
    ui_camera: Option<Single<'w, 's, Entity, With<I1UiCamera>>>,
    navigation: Res<'w, NavigationState>,
    presentation: Res<'w, PresentationState>,
    view_state: Res<'w, InterstellarViewState>,
    ui_overlays: Res<'w, UiOverlayState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    body_records: Query<'w, 's, &'static BodyRecord>,
    markers: Query<'w, 's, (&'static SystemMarker, &'static GlobalTransform)>,
    mut_state: ResMut<'w, NameIndicatorState>,
    mut_materials: ResMut<'w, Assets<PanelSurfaceMaterial>>,
    nodes: Query<
        'w,
        's,
        (
            &'static mut Node,
            &'static mut Visibility,
            &'static RelativeCursorPosition,
            &'static mut UiButton,
        ),
        (With<NameIndicatorNode>, Without<NameIndicatorSurface>),
    >,
    texts: Query<'w, 's, (&'static mut Text, &'static mut TextColor), With<NameIndicatorText>>,
}

pub(in crate::presentation) fn update_name_indicators(context: NameIndicatorContext) {
    let NameIndicatorContext {
        mut commands,
        time,
        palette,
        window,
        camera,
        ui_camera,
        navigation,
        presentation,
        view_state,
        ui_overlays,
        global_universe,
        body_records,
        markers,
        mut mut_state,
        mut mut_materials,
        mut nodes,
        mut texts,
    } = context;

    let Some(ui_camera_entity) = ui_camera.map(|single| *single) else {
        return;
    };

    let (camera, camera_transform, projection) = *camera;
    let viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    if viewport.x <= 1.0 || viewport.y <= 1.0 {
        return;
    }

    let delta_seconds = time.delta_secs().clamp(0.0, 0.1);
    let fade_step = if FADE_DURATION_SECONDS > 0.0 {
        delta_seconds / FADE_DURATION_SECONDS
    } else {
        1.0
    };

    let indicators_allowed = ui_overlays.mode.shows_selection_indicator()
        && view_state.source_blend_progress().is_none();

    let mut candidates = if indicators_allowed {
        if view_state.is_interstellar() {
            layout::collect_interstellar_candidates(
                camera,
                camera_transform,
                projection,
                viewport,
                &view_state,
                global_universe.as_deref(),
                &markers,
                &mut_state,
            )
        } else {
            layout::collect_system_candidates(
                camera,
                camera_transform,
                viewport,
                &navigation,
                &presentation,
                &body_records,
                &mut_state,
            )
        }
    } else {
        Vec::new()
    };

    candidates.sort_by(|left, right| {
        right
            .selected
            .cmp(&left.selected)
            .then_with(|| right.priority_score.total_cmp(&left.priority_score))
            .then_with(|| left.label.cmp(&right.label))
    });

    let safe_min = Vec2::new(VIEWPORT_MARGIN_PX, HUD_MARGIN_PX + TOP_BAR_HEIGHT_PX + 8.0);
    let safe_max = Vec2::new(
        (viewport.x - VIEWPORT_MARGIN_PX).max(safe_min.x + 1.0),
        (viewport.y - HUD_MARGIN_PX - BOTTOM_DOCK_HEIGHT_PX - 10.0).max(safe_min.y + 1.0),
    );

    let mut placed_rects: Vec<Rect> = Vec::with_capacity(MAX_VISIBLE_INDICATORS);
    let mut active_subjects: HashSet<IndicatorSubject> =
        HashSet::with_capacity(MAX_VISIBLE_INDICATORS);
    let mut ordered_visible: Vec<IndicatorSubject> = Vec::with_capacity(MAX_VISIBLE_INDICATORS);

    for candidate in candidates {
        if placed_rects.len() >= MAX_VISIBLE_INDICATORS {
            break;
        }
        let size = layout::estimate_plate_size(&candidate.label);
        let Some(rect) = layout::place_non_overlapping(
            candidate.anchor_px,
            candidate.projected_radius_px,
            size,
            safe_min,
            safe_max,
            &placed_rects,
        ) else {
            continue;
        };

        placed_rects.push(rect);
        active_subjects.insert(candidate.subject);
        ordered_visible.push(candidate.subject);

        let entry = mut_state
            .entries
            .entry(candidate.subject)
            .or_insert_with(|| TrackedIndicator {
                subject: candidate.subject,
                label: candidate.label.clone(),
                position_logical_px: rect.min,
                size_logical_px: rect.size(),
                opacity: 0.0,
                selected: candidate.selected,
                dot_color: candidate.dot_color,
                entity: None,
                surface_material: None,
                text_entity: None,
            });
        entry.label = candidate.label;
        entry.dot_color = candidate.dot_color;
        entry.position_logical_px = rect.min;
        entry.size_logical_px = rect.size();
        entry.selected = candidate.selected;
        entry.opacity = (entry.opacity + fade_step).min(1.0);
    }

    let mut expired = Vec::new();
    for (&subject, entry) in &mut mut_state.entries {
        if !active_subjects.contains(&subject) {
            entry.opacity = (entry.opacity - fade_step).max(0.0);
            if entry.opacity <= 0.001 {
                expired.push(subject);
            } else if ordered_visible.len() < MAX_VISIBLE_INDICATORS {
                ordered_visible.push(subject);
            }
        }
    }

    for subject in expired {
        if let Some(entry) = mut_state.entries.remove(&subject) {
            if let Some(entity) = entry.entity {
                commands.entity(entity).despawn();
            }
            if let Some(handle) = entry.surface_material {
                mut_materials.remove(handle.id());
            }
        }
    }

    for entry in mut_state.entries.values_mut() {
        let click_action = match entry.subject {
            IndicatorSubject::System(id) => UiButtonAction::SelectSystem(id),
            IndicatorSubject::Body(id) => UiButtonAction::FocusBody(id),
        };
        if entry.entity.is_none() {
            spawn_indicator_plate(
                &mut commands,
                ui_camera_entity,
                &palette,
                &mut mut_materials,
                entry,
                click_action,
            );
        } else {
            let mut hovered = false;
            if let Some(entity) = entry.entity
                && let Ok((mut node, mut visibility, cursor, mut button)) = nodes.get_mut(entity)
            {
                hovered = cursor.cursor_over();
                button.action = click_action;
                button.active = false;
                node.left = px(entry.position_logical_px.x);
                node.top = px(entry.position_logical_px.y);
                node.width = px(entry.size_logical_px.x);
                node.height = px(entry.size_logical_px.y);
                *visibility = if entry.opacity > 0.01 {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            if let Some(handle) = &entry.surface_material
                && let Some(mut material) = mut_materials.get_mut(handle)
            {
                material.set_name_indicator_state(&palette, entry.selected, hovered, entry.opacity);
            }
            if let Some(text_entity) = entry.text_entity
                && let Ok((mut text, mut color)) = texts.get_mut(text_entity)
            {
                if text.0 != entry.label {
                    text.0.clone_from(&entry.label);
                }
                color.0 = indicator_text_color(&palette, entry.selected, entry.opacity);
            }
        }
    }

    mut_state.ordered_visible = ordered_visible;
}

fn spawn_indicator_plate(
    commands: &mut Commands,
    ui_camera_entity: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
    entry: &mut TrackedIndicator,
    click_action: UiButtonAction,
) {
    let material_handle = materials.add(PanelSurfaceMaterial::name_indicator(
        palette,
        entry.selected,
        entry.opacity,
    ));
    let mut spawned_text = None;
    let root = commands
        .spawn((
            Name::new(format!("Name indicator {}", entry.label)),
            NameIndicatorNode,
            UiButton::new(click_action, UiButtonTone::Subtle),
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::NONE),
            GlobalZIndex(Z_NAME_INDICATORS),
            UiTargetCamera(ui_camera_entity),
            Node {
                position_type: PositionType::Absolute,
                left: px(entry.position_logical_px.x),
                top: px(entry.position_logical_px.y),
                width: px(entry.size_logical_px.x),
                height: px(entry.size_logical_px.y),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(5.0),
                padding: UiRect::horizontal(px(8.0)),
                ..default()
            },
        ))
        .with_children(|plate| {
            plate.spawn((
                NameIndicatorSurface,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0.0),
                    right: px(0.0),
                    top: px(0.0),
                    bottom: px(0.0),
                    ..default()
                },
                MaterialNode(material_handle.clone()),
            ));
            plate.spawn((
                Node {
                    width: px(5.0),
                    height: px(5.0),
                    border_radius: BorderRadius::all(px(3.0)),
                    ..default()
                },
                BackgroundColor(entry.dot_color),
            ));
            spawned_text = Some(
                plate
                    .spawn((
                        NameIndicatorText,
                        Text::new(entry.label.clone()),
                        TextFont::from_font_size(10.5),
                        TextColor(indicator_text_color(palette, entry.selected, entry.opacity)),
                    ))
                    .id(),
            );
        })
        .id();
    entry.entity = Some(root);
    entry.surface_material = Some(material_handle);
    entry.text_entity = spawned_text;
}

fn indicator_text_color(palette: &UiPalette, selected: bool, opacity: f32) -> Color {
    let base = if selected {
        palette.active_green
    } else {
        palette.text_primary
    };
    let srgba = base.to_srgba();
    Color::srgba(srgba.red, srgba.green, srgba.blue, opacity.clamp(0.0, 1.0))
}
