use std::collections::HashMap;

use super::{
    interstellar_view::{
        INTERSTELLAR_RENDER_LAYER, InterstellarViewState, SYSTEM_WORLD_RENDER_LAYER, SystemMarker,
    },
    screen_space_cues::ScreenSpaceCueMesh,
    starfield_exposure::StarfieldBackgroundMaterialBase,
    starfield_view::{
        StarfieldViewConfig, point_on_camera_plane, project_global_position_to_system_screen,
        project_world_position_to_screen,
    },
    state::{PresentationState, SystemCamera},
};
use crate::universe::{BodyId, GeneratedSystemMetadata, GlobalUniverse, SystemId};
use bevy::{camera::visibility::RenderLayers, ecs::system::SystemParam, prelude::*};

/// Dimensionless handoff progress by which the selected system's interstellar marker disappears.
pub(super) const SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS: f32 = 0.14;

/// Dimensionless camera progress after the selected marker has handed off to the system view.
pub(super) fn camera_pullback_progress(progress: f32) -> f32 {
    ((progress - SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS)
        / (1.0 - SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS))
        .clamp(0.0, 1.0)
}

pub(super) fn selected_system_marker_scale(progress: f32) -> f32 {
    (1.0 - smoothstep01(progress / SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS)).powi(2)
}

pub(super) type OriginalBackgroundLayersQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut RenderLayers,
    (
        With<StarfieldBackgroundMaterialBase>,
        Without<ScreenSpaceCueMesh>,
    ),
>;

pub(super) type OriginalCueLayersQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut RenderLayers,
    (
        With<ScreenSpaceCueMesh>,
        Without<StarfieldBackgroundMaterialBase>,
    ),
>;

#[derive(SystemParam)]
pub(super) struct SourceSceneCapture<'w, 's> {
    backgrounds: OriginalBackgroundLayersQuery<'w, 's>,
    cue_meshes: OriginalCueLayersQuery<'w, 's>,
}

pub(super) fn capture_source_view(mut source_scene: SourceSceneCapture) {
    for mut layers in &mut source_scene.backgrounds {
        *layers = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER);
    }
    for mut layers in &mut source_scene.cue_meshes {
        *layers = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER);
    }
}

pub(super) fn update_source_view_blend(
    view_state: ResMut<InterstellarViewState>,
    starfield_view: Option<ResMut<StarfieldViewConfig>>,
    global_universe: Option<Res<GlobalUniverse>>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    system_camera: Single<
        (&Camera, &Transform, &Projection),
        (With<SystemCamera>, Without<SystemMarker>),
    >,
    mut backgrounds: OriginalBackgroundLayersQuery,
    mut cue_meshes: OriginalCueLayersQuery,
    mut markers: Query<
        (&SystemMarker, &mut Transform),
        (With<SystemMarker>, Without<SystemCamera>),
    >,
    mut target_screen_positions: Local<HashMap<SystemId, Vec2>>,
) {
    let mut view_state = view_state;
    if let Some(progress) = view_state.source_blend_progress() {
        let opacity = 1.0 - smoothstep01(progress);
        let marker_scale = opacity * opacity;
        let selected_marker_scale = selected_system_marker_scale(progress);
        let camera_progress = smoothstep01(camera_pullback_progress(progress));
        let (system_camera, system_camera_transform, projection) = *system_camera;
        let Projection::Perspective(perspective) = projection else {
            return;
        };
        let Some(viewport_size) = system_camera.logical_viewport_size() else {
            return;
        };
        let vertical_fov_rad = perspective.fov;
        let source_camera_transform = view_state.source_interstellar_transform();
        target_screen_positions.clear();
        if let (Some(universe), Some(starfield_view)) =
            (global_universe.as_deref(), starfield_view.as_deref())
        {
            let view_input =
                view_state.transition_starfield_view_input(starfield_view.view_input());
            for record in universe.systems() {
                if record.id() == metadata.id {
                    continue;
                }
                if let Some(point) = project_global_position_to_system_screen(
                    record.localization().position_m(),
                    view_input,
                    *system_camera_transform,
                    vertical_fov_rad,
                    viewport_size,
                ) {
                    target_screen_positions.insert(record.id(), point.screen_position);
                }
            }
        }

        if let Some(source_camera_transform) = source_camera_transform {
            for (marker, mut transform) in &mut markers {
                if let Some((source_screen_position, source_depth)) =
                    project_world_position_to_screen(
                        marker.base_transform.translation,
                        source_camera_transform,
                        vertical_fov_rad,
                        viewport_size,
                    )
                {
                    let target_screen_position = if marker.system_id == metadata.id {
                        system_body_screen_position(
                            marker.body_id,
                            &presentation,
                            *system_camera_transform,
                            vertical_fov_rad,
                            viewport_size,
                        )
                    } else {
                        target_screen_positions.get(&marker.system_id).copied()
                    };
                    let screen_position = target_screen_position.as_ref().map_or(
                        source_screen_position,
                        |target_screen_position| {
                            source_screen_position.lerp(*target_screen_position, camera_progress)
                        },
                    );
                    transform.translation = point_on_camera_plane(
                        source_camera_transform,
                        screen_position,
                        source_depth,
                        vertical_fov_rad,
                        viewport_size,
                    );
                    transform.rotation = marker.base_transform.rotation;
                }
                let target_marker_scale = if marker.system_id == metadata.id {
                    selected_marker_scale
                } else {
                    1.0
                };
                transform.scale =
                    Vec3::splat(marker.base_scale * marker_scale * target_marker_scale);
            }
        } else {
            for (marker, mut transform) in &mut markers {
                let target_marker_scale = if marker.system_id == metadata.id {
                    selected_marker_scale
                } else {
                    1.0
                };
                transform.scale =
                    Vec3::splat(marker.base_scale * marker_scale * target_marker_scale);
            }
        }
        return;
    }

    for mut layers in &mut backgrounds {
        *layers = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER).with(INTERSTELLAR_RENDER_LAYER);
    }
    for mut layers in &mut cue_meshes {
        *layers = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER).with(INTERSTELLAR_RENDER_LAYER);
    }
    for (marker, mut transform) in &mut markers {
        *transform = marker.base_transform;
    }

    match view_state.mode {
        crate::presentation::actions::PresentationViewMode::Interstellar => {
            if let Some(source_view) = view_state.finish_starfield_camera_path()
                && let Some(mut starfield_view) = starfield_view
            {
                *starfield_view = source_view;
            }
        }
        crate::presentation::actions::PresentationViewMode::System => {}
    }
}

fn system_body_screen_position(
    body_id: BodyId,
    presentation: &PresentationState,
    camera_transform: Transform,
    vertical_fov_rad: f32,
    viewport: Vec2,
) -> Option<Vec2> {
    presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)
        .and_then(|index| presentation.display_positions.get(index).copied())
        .and_then(|position| {
            project_world_position_to_screen(position, camera_transform, vertical_fov_rad, viewport)
        })
        .map(|(screen_position, _)| screen_position)
}

pub(super) fn smoothstep01(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}
