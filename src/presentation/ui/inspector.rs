mod views;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

use super::{
    interactions::UiPointerBlockingPanel,
    panel_surface::PanelSurfaceMaterial,
    theme::{HUD_MARGIN_PX, INSPECTOR_WIDTH_PX, TOP_BAR_HEIGHT_PX, UiPalette, Z_PANELS},
};
use crate::presentation::{
    navigation::{NavigationMode, NavigationState},
    scene::{InterstellarViewState, PresentationState},
};
use crate::universe::{
    BodyId, BodyKind, BodyRecord, ColonyNetworkState, GeneratedSystemMetadata, GlobalUniverse,
    HabitabilityScreenRuntime, OrbitalFrameRecord, SystemId,
};

#[derive(Component)]
pub(super) struct InspectorPanelRoot;

#[derive(Component)]
pub(super) struct InspectorContentContainer;

#[derive(Clone, Eq, PartialEq)]
enum InspectorTargetKey {
    None,
    System {
        system_id: SystemId,
        active_system_id: SystemId,
        world_seed: u64,
    },
    Body {
        body_id: BodyId,
        nav_mode: NavigationMode,
        system_seed: u64,
        hab_grid_rev: u64,
        colony_population: Option<u64>,
        rocket_target: Option<BodyId>,
    },
}

#[derive(Default)]
pub(super) struct InspectorCache {
    last_target: Option<InspectorTargetKey>,
}

pub(super) fn spawn_inspector_panel(
    commands: &mut Commands,
    ui_camera: Entity,
    palette: &UiPalette,
    materials: &mut Assets<PanelSurfaceMaterial>,
) {
    commands
        .spawn((
            Name::new("HUD right inspector panel"),
            InspectorPanelRoot,
            UiPointerBlockingPanel,
            RelativeCursorPosition::default(),
            FocusPolicy::Block,
            GlobalZIndex(Z_PANELS),
            UiTargetCamera(ui_camera),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                right: px(HUD_MARGIN_PX),
                top: px(HUD_MARGIN_PX + TOP_BAR_HEIGHT_PX + 10.0),
                width: px(INSPECTOR_WIDTH_PX),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(16.0)),
                ..default()
            },
        ))
        .with_children(|panel| {
            panel.spawn((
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

            panel.spawn((
                InspectorContentContainer,
                Node {
                    width: percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10.0),
                    ..default()
                },
            ));
        });
}

#[derive(SystemParam)]
pub(in crate::presentation) struct InspectorUpdateContext<'w, 's> {
    commands: Commands<'w, 's>,
    palette: Res<'w, UiPalette>,
    view_state: Res<'w, InterstellarViewState>,
    navigation: Res<'w, NavigationState>,
    presentation: Res<'w, PresentationState>,
    metadata: Res<'w, GeneratedSystemMetadata>,
    habitability: Res<'w, HabitabilityScreenRuntime>,
    colony_network: Res<'w, ColonyNetworkState>,
    global_universe: Option<Res<'w, GlobalUniverse>>,
    body_records: Query<'w, 's, &'static BodyRecord>,
    frame_records: Query<'w, 's, &'static OrbitalFrameRecord>,
    cache: Local<'s, InspectorCache>,
    panel_root: Single<'w, 's, &'static mut Node, With<InspectorPanelRoot>>,
    content_container:
        Single<'w, 's, (Entity, Option<&'static Children>), With<InspectorContentContainer>>,
}

pub(in crate::presentation) fn update_inspector_panel(context: InspectorUpdateContext) {
    let InspectorUpdateContext {
        mut commands,
        palette,
        view_state,
        navigation,
        presentation,
        metadata,
        habitability,
        colony_network,
        global_universe,
        body_records,
        frame_records,
        mut cache,
        mut panel_root,
        content_container,
    } = context;

    let target_key = if view_state.is_interstellar() {
        let selected_system = view_state
            .system_lock()
            .map(|lock| lock.system_id)
            .or_else(|| view_state.selected_system_id());
        match selected_system {
            Some(system_id) => InspectorTargetKey::System {
                system_id,
                active_system_id: metadata.id,
                world_seed: global_universe
                    .as_deref()
                    .map_or(0, GlobalUniverse::world_seed),
            },
            None => InspectorTargetKey::None,
        }
    } else if let Some(body_id) = navigation.selected_body {
        let colony_population = colony_network.colony_on_body(body_id).map(|c| c.population);
        let rocket_target = colony_network.next_colony_target(metadata.id, body_id, body_id);
        InspectorTargetKey::Body {
            body_id,
            nav_mode: navigation.mode,
            system_seed: metadata.seed,
            hab_grid_rev: habitability.grid_revision(),
            colony_population,
            rocket_target,
        }
    } else {
        InspectorTargetKey::None
    };

    panel_root.display = if matches!(target_key, InspectorTargetKey::None) {
        Display::None
    } else {
        Display::Flex
    };

    if cache.last_target.as_ref() == Some(&target_key) {
        return;
    }

    let (container_entity, children) = content_container.into_inner();
    if let Some(existing) = children {
        for child in existing.iter() {
            commands.entity(child).despawn();
        }
    }

    match &target_key {
        InspectorTargetKey::None => {}
        InspectorTargetKey::System { system_id, .. } => {
            if let Some(universe) = global_universe.as_deref()
                && let Some(record) = universe.system(*system_id)
            {
                let active_pos = universe
                    .system(metadata.id)
                    .map(|r| r.localization().position_m());
                views::build_system_inspector(
                    &mut commands,
                    container_entity,
                    record,
                    active_pos,
                    &palette,
                );
            }
        }
        InspectorTargetKey::Body {
            body_id,
            nav_mode,
            rocket_target,
            ..
        } => {
            if let Some(body_link) = presentation
                .bodies
                .iter()
                .find(|body| body.body_id == *body_id)
                && let Ok(record) = body_records.get(body_link.domain_entity)
            {
                let host_mass_kg =
                    resolve_host_mass_kg(record, &presentation, &body_records, &frame_records);
                let moon_counts = count_body_moons(*body_id, &presentation, &body_records);
                let hab_assessment = habitability
                    .screen()
                    .planet_assessments
                    .iter()
                    .find(|assessment| assessment.planet_id == *body_id)
                    .copied();
                let colony = colony_network.colony_on_body(*body_id);
                views::build_body_inspector(
                    &mut commands,
                    container_entity,
                    record,
                    host_mass_kg,
                    moon_counts,
                    hab_assessment,
                    colony,
                    *rocket_target,
                    *nav_mode,
                    &palette,
                );
            }
        }
    }

    cache.last_target = Some(target_key);
}

fn resolve_host_mass_kg(
    record: &BodyRecord,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
) -> Option<f64> {
    if let Some(parent_id) = record.parent {
        return presentation
            .bodies
            .iter()
            .find(|b| b.body_id == parent_id)
            .and_then(|b| body_records.get(b.domain_entity).ok())
            .map(|r| r.mass_kg);
    }
    if let Some(frame_id) = record.parent_frame {
        return presentation
            .frames
            .iter()
            .find(|f| f.id == frame_id)
            .and_then(|f| frame_records.get(f.domain_entity).ok())
            .map(|f| f.mass_kg);
    }
    None
}

fn count_body_moons(
    planet_id: BodyId,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> (usize, usize) {
    let mut major = 0;
    let mut minor = 0;
    for body in &presentation.bodies {
        if let Ok(record) = body_records.get(body.domain_entity)
            && record.parent == Some(planet_id)
        {
            match record.kind {
                BodyKind::RockyMoon | BodyKind::IcyMoon => major += 1,
                BodyKind::MinorMoon => minor += 1,
                _ => {}
            }
        }
    }
    (major, minor)
}
