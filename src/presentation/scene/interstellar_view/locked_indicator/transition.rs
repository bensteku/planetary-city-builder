use super::super::{InterstellarViewState, SystemMarkerDerivation};
use crate::presentation::scene::{
    starfield_view::{point_on_camera_plane, project_world_position_to_screen},
    state::PresentationState,
    transition_blend::smoothstep01,
};
use bevy::prelude::*;

pub(super) fn blended_marker_center(
    view_state: &InterstellarViewState,
    marker: &SystemMarkerDerivation,
    presentation: &PresentationState,
    system_camera_transform: Transform,
    vertical_fov_rad: f32,
    viewport_size: Vec2,
    progress: f32,
) -> Option<Vec3> {
    let source_camera_transform = view_state.source_interstellar_transform()?;
    let source_center = (marker.position_du - view_state.catalog_center_du).as_vec3();
    let (source_screen_position, source_depth) = project_world_position_to_screen(
        source_center,
        source_camera_transform,
        vertical_fov_rad,
        viewport_size,
    )?;

    let mut target_screen_position = Vec2::ZERO;
    let mut target_count = 0;
    for body_id in marker.center_body_ids() {
        let Some(index) = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == body_id)
        else {
            continue;
        };
        let Some(&body_position) = presentation.display_positions.get(index) else {
            continue;
        };
        let Some((screen_position, _)) = project_world_position_to_screen(
            body_position,
            system_camera_transform,
            vertical_fov_rad,
            viewport_size,
        ) else {
            continue;
        };
        target_screen_position += screen_position;
        target_count += 1;
    }
    if target_count > 0 {
        target_screen_position /= target_count as f32;
    } else {
        target_screen_position = source_screen_position;
    }

    let screen_position =
        source_screen_position.lerp(target_screen_position, smoothstep01(progress));
    Some(point_on_camera_plane(
        source_camera_transform,
        screen_position,
        source_depth,
        vertical_fov_rad,
        viewport_size,
    ))
}
