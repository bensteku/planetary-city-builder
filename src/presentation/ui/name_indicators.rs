use std::collections::HashMap;

use bevy::prelude::*;

use super::{BOTTOM_BAR_HEIGHT, PanelSurfaceMaterial};
use crate::{
    presentation::{
        navigation::NavigationState,
        scene::{
            InterstellarViewState, PresentationState, SystemCamera, SystemGizmoOverlayCamera,
            SystemMarker,
        },
    },
    universe::{BodyId, BodyRecord, GlobalUniverse, SystemId},
};

mod collect;
mod labels;
mod layout;

const NAME_INDICATOR_HEIGHT_PX: f32 = 25.0;
const NAME_INDICATOR_GAP_PX: f32 = 8.0;
const NAME_INDICATOR_SAFE_EDGE_PX: f32 = 6.0;
const NAME_INDICATOR_FADE_SECONDS: f32 = 0.22;
const NAME_INDICATOR_APPEAR_DIAMETER_PX: f32 = 11.0;
const NAME_INDICATOR_DISAPPEAR_DIAMETER_PX: f32 = 7.0;
const MAX_VISIBLE_NAME_INDICATORS: usize = 48;

#[derive(Component)]
pub(in crate::presentation) struct I1UiCamera;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(in crate::presentation) enum IndicatorSubject {
    System(SystemId),
    Body(BodyId),
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct NameIndicatorSnapshot {
    pub(in crate::presentation) subject: IndicatorSubject,
    pub(in crate::presentation) alpha: f32,
    pub(in crate::presentation) screen_position_px: Vec2,
    pub(in crate::presentation) active: bool,
    pub(in crate::presentation) fading_out: bool,
}

#[derive(Resource, Default)]
pub(in crate::presentation) struct NameIndicatorState {
    pub(in crate::presentation) displayed: Vec<NameIndicatorSnapshot>,
}

struct IndicatorCandidate {
    subject: IndicatorSubject,
    anchor: Vec2,
    projected_diameter_px: f32,
    name_length: usize,
    active: bool,
}

struct IndicatorEntry {
    entity: Entity,
    material: Handle<PanelSurfaceMaterial>,
    alpha: f32,
    active: bool,
    position: Vec2,
    seen: bool,
}

#[derive(Default)]
pub(in crate::presentation) struct IndicatorScratch {
    marker_samples: Vec<collect::MarkerSample>,
    candidates: Vec<IndicatorCandidate>,
    accepted_rects: Vec<layout::LabelRect>,
    removals: Vec<IndicatorSubject>,
    entries: HashMap<IndicatorSubject, IndicatorEntry>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::presentation) fn update_name_indicators(
    mut commands: Commands,
    time: Res<Time<Real>>,
    navigation: Res<NavigationState>,
    view_state: Res<InterstellarViewState>,
    presentation: Res<PresentationState>,
    global_universe: Option<Res<GlobalUniverse>>,
    body_records: Query<&BodyRecord>,
    body_proxies: Query<(&GlobalTransform, &Visibility)>,
    system_markers: Query<(&SystemMarker, &GlobalTransform, &Visibility)>,
    system_camera: Single<(&Camera, &GlobalTransform), With<SystemCamera>>,
    overlay_camera: Single<(&Camera, &GlobalTransform), With<SystemGizmoOverlayCamera>>,
    ui_camera: Single<Entity, With<I1UiCamera>>,
    mut label_nodes: Query<(&mut Node, &mut Text, &mut TextColor)>,
    mut materials: ResMut<Assets<PanelSurfaceMaterial>>,
    mut indicator_state: ResMut<NameIndicatorState>,
    mut scratch: Local<IndicatorScratch>,
) {
    indicator_state.displayed.clear();
    let ui_camera = *ui_camera;
    let interstellar_labels =
        view_state.is_interstellar() || view_state.source_blend_progress().is_some();
    let (render_camera, camera_transform) = if interstellar_labels {
        overlay_camera.into_inner()
    } else {
        system_camera.into_inner()
    };
    for entry in scratch.entries.values_mut() {
        entry.seen = false;
    }
    let Some(viewport_size) = render_camera.logical_viewport_size() else {
        labels::fade_unseen_labels(
            &mut commands,
            &mut label_nodes,
            &mut materials,
            &mut scratch,
            time.delta_secs(),
        );
        refresh_indicator_state(&mut indicator_state, &scratch);
        return;
    };

    scratch.candidates.clear();
    scratch.accepted_rects.clear();
    scratch.marker_samples.clear();

    let IndicatorScratch {
        marker_samples,
        candidates,
        ..
    } = &mut *scratch;
    if interstellar_labels {
        collect::collect_system_candidates(
            render_camera,
            camera_transform,
            viewport_size,
            view_state.selected_system_id(),
            &system_markers,
            global_universe.as_deref(),
            marker_samples,
            candidates,
        );
    } else {
        collect::collect_body_candidates(
            render_camera,
            camera_transform,
            viewport_size,
            navigation.selected_body,
            &presentation,
            &body_records,
            &body_proxies,
            candidates,
        );
    }

    scratch.candidates.sort_unstable_by(|left, right| {
        right
            .active
            .cmp(&left.active)
            .then_with(|| {
                right
                    .projected_diameter_px
                    .total_cmp(&left.projected_diameter_px)
            })
            .then_with(|| left.subject.cmp(&right.subject))
    });

    let mut visible_count = 0;
    let IndicatorScratch {
        candidates,
        accepted_rects,
        entries,
        ..
    } = &mut *scratch;
    for candidate in candidates.iter() {
        if visible_count >= MAX_VISIBLE_NAME_INDICATORS {
            break;
        }
        let previous_alpha = entries
            .get(&candidate.subject)
            .map_or(0.0, |entry| entry.alpha);
        let size_threshold = if previous_alpha > 0.0 {
            NAME_INDICATOR_DISAPPEAR_DIAMETER_PX
        } else {
            NAME_INDICATOR_APPEAR_DIAMETER_PX
        };
        if !candidate.active && candidate.projected_diameter_px < size_threshold {
            continue;
        }

        let width = layout::label_width(candidate.name_length);
        let Some((position, rect)) =
            layout::place_label(candidate.anchor, width, viewport_size, accepted_rects)
        else {
            continue;
        };
        accepted_rects.push(rect);
        visible_count += 1;

        let name = match candidate.subject {
            IndicatorSubject::System(id) => global_universe
                .as_deref()
                .and_then(|universe| universe.system(id))
                .map(|record| record.system().name.as_str()),
            IndicatorSubject::Body(id) => presentation
                .bodies
                .iter()
                .find(|body| body.body_id == id)
                .and_then(|body| body_records.get(body.domain_entity).ok())
                .map(|record| record.name.as_str()),
        };
        let Some(name) = name else {
            continue;
        };
        labels::update_or_spawn_label(
            &mut commands,
            &mut label_nodes,
            &mut materials,
            entries,
            candidate.subject,
            name,
            position,
            width,
            candidate.active,
            ui_camera,
            time.delta_secs(),
        );
    }

    labels::fade_unseen_labels(
        &mut commands,
        &mut label_nodes,
        &mut materials,
        &mut scratch,
        time.delta_secs(),
    );
    refresh_indicator_state(&mut indicator_state, &scratch);
}

fn refresh_indicator_state(state: &mut NameIndicatorState, scratch: &IndicatorScratch) {
    state.displayed.extend(
        scratch
            .entries
            .iter()
            .filter(|(_, entry)| entry.alpha > 0.0)
            .map(|(subject, entry)| NameIndicatorSnapshot {
                subject: *subject,
                alpha: entry.alpha,
                screen_position_px: entry.position,
                active: entry.active,
                fading_out: !entry.seen,
            }),
    );
    state
        .displayed
        .sort_unstable_by_key(|indicator| indicator.subject);
}
