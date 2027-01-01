mod rows;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, Overflow, RelativeCursorPosition, ScrollPosition},
};

use super::{
    interactions::{
        UiButton, UiButtonAction, UiButtonTone, UiChromeState, UiPointerBlockingPanel,
        UiScrollableList, interactive_bundle,
    },
    panel_surface::PanelSurfaceMaterial,
    theme::{
        BOTTOM_DOCK_HEIGHT_PX, DRAWER_WIDTH_PX, HUD_MARGIN_PX, TOP_BAR_HEIGHT_PX, UiPalette,
        Z_PANELS,
    },
};
use crate::presentation::{
    actions::PresentationViewMode,
    navigation::NavigationState,
    scene::{InterstellarViewState, PresentationState},
};
use crate::universe::{BodyRecord, ColonyNetworkState, GeneratedSystemMetadata, GlobalUniverse};

#[derive(Component)]
pub(super) struct NavigatorDrawerRoot;

#[derive(Component)]
pub(super) struct NavigatorHeaderTitle;

#[derive(Component)]
pub(super) struct NavigatorMinorToggleNode;

#[derive(Component)]
pub(super) struct NavigatorMinorToggleText;

#[derive(Component)]
pub(super) struct NavigatorListContainer;

#[derive(Default, Eq, PartialEq)]
struct NavigatorSnapshotKey {
    open: bool,
    mode: PresentationViewMode,
    active_system_id: u64,
    active_system_seed: u64,
    body_count: usize,
    catalog_count: usize,
    world_seed: u64,
    colony_count: usize,
    show_minor_moons: bool,
}

#[derive(Default)]
pub(super) struct NavigatorCache {
    last_key: Option<NavigatorSnapshotKey>,
}

pub(super) fn spawn_navigator_drawer(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD left navigator drawer"),
            NavigatorDrawerRoot,
            UiPointerBlockingPanel,
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            GlobalZIndex(Z_PANELS),
            UiTargetCamera(ui_camera),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: px(HUD_MARGIN_PX),
                top: px(HUD_MARGIN_PX + TOP_BAR_HEIGHT_PX + 10.0),
                bottom: px(HUD_MARGIN_PX + BOTTOM_DOCK_HEIGHT_PX + 12.0),
                width: px(DRAWER_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: px(10.0),
                padding: UiRect::all(px(14.0)),
                ..default()
            },
        ))
        .with_children(|drawer| {
            drawer.spawn((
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

            drawer
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        NavigatorHeaderTitle,
                        Text::new("SYSTEM CATALOG"),
                        TextFont::from_font_size(11.5),
                        TextColor(palette.accent_orange),
                    ));
                    header
                        .spawn((
                            interactive_bundle(
                                UiButtonAction::ToggleNavigator,
                                UiButtonTone::Subtle,
                            ),
                            Node {
                                padding: UiRect::axes(px(6.0), px(2.0)),
                                border: UiRect::all(px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                        ))
                        .with_children(|close| {
                            close.spawn((
                                Text::new("HIDE"),
                                TextFont::from_font_size(9.5),
                                TextColor(palette.text_secondary),
                            ));
                        });
                });

            drawer
                .spawn((
                    NavigatorMinorToggleNode,
                    interactive_bundle(UiButtonAction::ToggleMinorMoons, UiButtonTone::Standard),
                    Node {
                        display: Display::None,
                        padding: UiRect::axes(px(8.0), px(4.0)),
                        border: UiRect::all(px(1.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(palette.surface_recessed),
                    BorderColor::all(palette.border_subtle),
                ))
                .with_children(|toggle| {
                    toggle.spawn((
                        NavigatorMinorToggleText,
                        Text::new("SHOW MINOR MOONS"),
                        TextFont::from_font_size(9.5),
                        TextColor(palette.text_secondary),
                    ));
                });

            drawer.spawn((
                NavigatorListContainer,
                UiScrollableList { max_scroll_px: 0.0 },
                RelativeCursorPosition::default(),
                ScrollPosition::default(),
                Node {
                    flex_grow: 1.0,
                    min_height: px(0.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(4.0),
                    overflow: Overflow::scroll_y(),
                    padding: UiRect::right(px(2.0)),
                    ..default()
                },
            ));
        });
}

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::presentation) struct NavigatorUpdateContext<'w, 's> {
    commands: Commands<'w, 's>,
    palette: Res<'w, UiPalette>,
    chrome: Res<'w, UiChromeState>,
    view_state: Res<'w, InterstellarViewState>,
    navigation: Res<'w, NavigationState>,
    presentation: Res<'w, PresentationState>,
    metadata: Res<'w, GeneratedSystemMetadata>,
    colony_network: Res<'w, ColonyNetworkState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    body_records: Query<'w, 's, &'static BodyRecord>,
    cache: Local<'s, NavigatorCache>,
    drawer_root: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<NavigatorDrawerRoot>,
            Without<NavigatorMinorToggleNode>,
            Without<NavigatorListContainer>,
        ),
    >,
    header_title: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<NavigatorHeaderTitle>,
            Without<NavigatorMinorToggleText>,
        ),
    >,
    minor_toggle_node: Single<
        'w,
        's,
        (&'static mut Node, &'static mut UiButton),
        (
            With<NavigatorMinorToggleNode>,
            Without<NavigatorDrawerRoot>,
            Without<NavigatorListContainer>,
        ),
    >,
    minor_toggle_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<NavigatorMinorToggleText>,
            Without<NavigatorHeaderTitle>,
        ),
    >,
    list_container: Single<
        'w,
        's,
        (
            Entity,
            &'static mut UiScrollableList,
            &'static mut ScrollPosition,
            Option<&'static Children>,
        ),
        With<NavigatorListContainer>,
    >,
    row_buttons: Query<'w, 's, &'static mut UiButton, Without<NavigatorMinorToggleNode>>,
}

pub(in crate::presentation) fn update_navigator_drawer(context: NavigatorUpdateContext) {
    let NavigatorUpdateContext {
        mut commands,
        palette,
        chrome,
        view_state,
        navigation,
        presentation,
        metadata,
        colony_network,
        global_universe,
        body_records,
        mut cache,
        mut drawer_root,
        mut header_title,
        mut minor_toggle_node,
        mut minor_toggle_text,
        mut list_container,
        mut row_buttons,
    } = context;

    let is_interstellar = view_state.is_interstellar();
    drawer_root.display = if chrome.navigator_open {
        Display::Flex
    } else {
        Display::None
    };

    if !chrome.navigator_open {
        return;
    }

    minor_toggle_node.0.display = if is_interstellar {
        Display::None
    } else {
        Display::Flex
    };
    minor_toggle_node.1.active = chrome.show_minor_moons;
    minor_toggle_text.0 = if chrome.show_minor_moons {
        "MINOR MOONS: SHOWN"
    } else {
        "MINOR MOONS: HIDDEN"
    }
    .to_owned();

    let (catalog_count, world_seed) = global_universe
        .as_deref()
        .map_or((0, 0), |u| (u.system_count(), u.world_seed()));

    let colony_count = colony_network.colonies_in_system(metadata.id).count();
    let key = NavigatorSnapshotKey {
        open: chrome.navigator_open,
        mode: view_state.mode(),
        active_system_id: metadata.id.0,
        active_system_seed: metadata.seed,
        body_count: presentation.bodies.len(),
        catalog_count,
        world_seed,
        colony_count,
        show_minor_moons: chrome.show_minor_moons,
    };

    if cache.last_key.as_ref() != Some(&key) {
        header_title.0 = if is_interstellar {
            format!("SYSTEM CATALOG ({catalog_count})")
        } else {
            format!("BODIES ({})", presentation.bodies.len())
        };

        let (container_entity, ref mut scroll_list, ref mut scroll_pos, children) = *list_container;
        if let Some(existing) = children {
            for child in existing.iter() {
                commands.entity(child).despawn();
            }
        }
        scroll_pos.y = 0.0;

        let item_count = if is_interstellar {
            rows::spawn_catalog_rows(
                &mut commands,
                container_entity,
                global_universe.as_deref(),
                &palette,
            )
        } else {
            rows::spawn_body_rows(
                &mut commands,
                container_entity,
                &presentation,
                &body_records,
                &colony_network,
                chrome.show_minor_moons,
                &palette,
            )
        };

        scroll_list.max_scroll_px = (item_count as f32 * 34.0 - 240.0).max(0.0);
        cache.last_key = Some(key);
    }

    let selected_system = view_state
        .system_lock()
        .map(|lock| lock.system_id)
        .or_else(|| view_state.selected_system_id());
    let selected_body = navigation.selected_body;

    for mut btn in &mut row_buttons {
        match btn.action {
            UiButtonAction::SelectSystem(system_id) => {
                btn.active = selected_system == Some(system_id);
            }
            UiButtonAction::FocusBody(body_id) => {
                btn.active = selected_body == Some(body_id);
            }
            _ => {}
        }
    }
}
