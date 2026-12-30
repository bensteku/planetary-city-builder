use std::collections::HashMap;

use super::{
    config::{StarfieldPresentationSettings, StarfieldViewConfig},
    system_sources::{SystemStarfieldSource, system_starfield_color, system_starfield_intensity},
};
use crate::{
    presentation::scene::{
        interstellar_view::SystemMarker,
        screen_space_cues::{DistantCueInputs, actual_system_point_input},
        starfield_dust::transmission,
    },
    starfield::{StarfieldOffsetM, StarfieldPositionM, StarfieldViewInput},
    universe::SystemId,
};
use bevy::prelude::*;

/// Dimensionless maximum screen-space distance, in viewport widths, for off-screen system proxies.
const MAX_TRANSITION_SCREEN_RADIUS_VIEWPORTS: f32 = 2.0;

pub(super) struct SystemStarfieldCueFrame<'a> {
    pub(super) camera_transform: Transform,
    pub(super) source_camera_transform: Option<Transform>,
    pub(super) starfield_view: &'a StarfieldViewConfig,
    pub(super) dust_masks:
        &'a [Option<crate::presentation::scene::starfield_dust::DustCloudMask>; 2],
    pub(super) view_input: StarfieldViewInput,
    pub(super) active_system_id: SystemId,
    pub(super) progress: f32,
    pub(super) proxy_depth: f32,
    pub(super) vertical_fov_rad: f32,
    pub(super) viewport: UVec2,
    pub(super) settings: StarfieldPresentationSettings,
}

#[derive(Clone, Copy)]
pub(in crate::presentation::scene) struct LocalizedSystemPoint {
    pub(in crate::presentation::scene) screen_position: Vec2,
    pub(in crate::presentation::scene) distance_m: f64,
    pub(in crate::presentation::scene) direction_starfield: StarfieldOffsetM,
    pub(in crate::presentation::scene) in_front_of_camera: bool,
}

pub(in crate::presentation::scene) fn project_global_position_to_system_screen(
    position_m: StarfieldPositionM,
    view_input: StarfieldViewInput,
    camera_transform: Transform,
    vertical_fov_rad: f32,
    viewport: Vec2,
) -> Option<LocalizedSystemPoint> {
    if !viewport.is_finite()
        || viewport.x <= 0.0
        || viewport.y <= 0.0
        || !vertical_fov_rad.is_finite()
        || !(0.0..std::f32::consts::PI).contains(&vertical_fov_rad)
    {
        return None;
    }
    let offset = position_m.offset_from(view_input.observer_position_m);
    let distance_m = offset.length_m()?;
    if distance_m <= 0.0 {
        return None;
    }
    let direction_starfield = StarfieldOffsetM::new(
        offset.x_m / distance_m,
        offset.y_m / distance_m,
        offset.z_m / distance_m,
    );
    let direction_system = view_input
        .system_to_starfield_rotation
        .starfield_to_system(direction_starfield)?;
    let direction_camera = camera_transform.rotation.inverse()
        * Vec3::new(
            direction_system.x_m as f32,
            direction_system.y_m as f32,
            direction_system.z_m as f32,
        );
    if !direction_camera.is_finite() {
        return None;
    }

    let in_front_of_camera = direction_camera.z < -f32::EPSILON;
    let screen_position = if in_front_of_camera {
        let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
        let aspect_ratio = viewport.x / viewport.y;
        let projected_depth = -direction_camera.z;
        Vec2::new(
            0.5 + direction_camera.x / (2.0 * projected_depth * tangent_half_fov * aspect_ratio),
            0.5 - direction_camera.y / (2.0 * projected_depth * tangent_half_fov),
        )
    } else {
        // A direction behind the camera has no finite perspective projection. Keep its proxy
        // travelling off-screen along the horizon direction instead of freezing at its source.
        let horizon_direction = Vec2::new(direction_camera.x, -direction_camera.y)
            .try_normalize()
            .unwrap_or(Vec2::Y);
        Vec2::splat(0.5) + horizon_direction * MAX_TRANSITION_SCREEN_RADIUS_VIEWPORTS
    };
    let screen_offset = screen_position - Vec2::splat(0.5);
    let screen_position =
        Vec2::splat(0.5) + screen_offset.clamp_length_max(MAX_TRANSITION_SCREEN_RADIUS_VIEWPORTS);
    screen_position.is_finite().then_some(LocalizedSystemPoint {
        screen_position,
        distance_m,
        direction_starfield,
        in_front_of_camera,
    })
}

pub(in crate::presentation::scene) fn project_world_position_to_screen(
    position: Vec3,
    camera_transform: Transform,
    vertical_fov_rad: f32,
    viewport: Vec2,
) -> Option<(Vec2, f32)> {
    if !position.is_finite()
        || !viewport.is_finite()
        || viewport.x <= 0.0
        || viewport.y <= 0.0
        || !vertical_fov_rad.is_finite()
        || !(0.0..std::f32::consts::PI).contains(&vertical_fov_rad)
    {
        return None;
    }
    let camera_local =
        camera_transform.rotation.inverse() * (position - camera_transform.translation);
    let depth = -camera_local.z;
    if !camera_local.is_finite() || depth <= 0.0 {
        return None;
    }
    let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
    let aspect_ratio = viewport.x / viewport.y;
    let screen_position = Vec2::new(
        0.5 + camera_local.x / (2.0 * depth * tangent_half_fov * aspect_ratio),
        0.5 - camera_local.y / (2.0 * depth * tangent_half_fov),
    );
    screen_position
        .is_finite()
        .then_some((screen_position, depth))
}

pub(super) fn append_system_starfield_cues(
    frame: SystemStarfieldCueFrame<'_>,
    sources: &[SystemStarfieldSource],
    system_markers: &Query<&SystemMarker>,
    marker_screen_positions: &mut HashMap<SystemId, (Vec2, usize)>,
    distant_inputs: &mut DistantCueInputs,
) -> usize {
    let eased_progress = smoothstep01(frame.progress);
    marker_screen_positions.clear();
    if let Some(source_camera_transform) = frame.source_camera_transform {
        for marker in system_markers {
            let Some((screen_position, _)) = project_world_position_to_screen(
                marker.base_transform.translation,
                source_camera_transform,
                frame.vertical_fov_rad,
                frame.viewport.as_vec2(),
            ) else {
                continue;
            };
            let entry = marker_screen_positions
                .entry(marker.system_id)
                .or_insert((Vec2::ZERO, 0));
            entry.0 += screen_position;
            entry.1 += 1;
        }
    }

    let mut examined = 0;
    for source in sources {
        if examined >= frame.settings.maximum_candidates_examined {
            break;
        }
        examined += 1;
        if source.system_id == frame.active_system_id {
            continue;
        }
        let Some(localized) = project_global_position_to_system_screen(
            source.position_m,
            frame.view_input,
            frame.camera_transform,
            frame.vertical_fov_rad,
            frame.viewport.as_vec2(),
        ) else {
            continue;
        };
        if !localized.in_front_of_camera {
            continue;
        }
        let marker_screen_position =
            marker_screen_positions
                .get(&source.system_id)
                .and_then(|(position_sum, count)| {
                    (*count > 0).then_some(*position_sum / *count as f32)
                });
        let screen_position = marker_screen_position.map_or(localized.screen_position, |start| {
            start.lerp(localized.screen_position, eased_progress)
        });
        let world_position = point_on_camera_plane(
            frame.camera_transform,
            screen_position,
            frame.proxy_depth,
            frame.vertical_fov_rad,
            frame.viewport.as_vec2(),
        );
        let Some(intensity) =
            system_starfield_intensity(*source, localized.distance_m, frame.starfield_view)
        else {
            continue;
        };
        let Some(input) = actual_system_point_input(
            source.system_id,
            world_position,
            system_starfield_color(*source),
            intensity
                * frame.progress
                * transmission(
                    frame.dust_masks,
                    localized.direction_starfield,
                    localized.distance_m,
                ),
            frame.settings.point_diameter_px,
        )
        .filter(|input| input.linear_intensity >= frame.settings.minimum_visible_intensity) else {
            continue;
        };
        distant_inputs.push(input);
    }
    examined
}

pub(in crate::presentation::scene) fn point_on_camera_plane(
    camera_transform: Transform,
    screen_position: Vec2,
    depth: f32,
    vertical_fov_rad: f32,
    viewport: Vec2,
) -> Vec3 {
    let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
    let aspect_ratio = viewport.x / viewport.y.max(1.0);
    let camera_local_position = Vec3::new(
        (screen_position.x * 2.0 - 1.0) * depth * tangent_half_fov * aspect_ratio,
        (1.0 - screen_position.y * 2.0) * depth * tangent_half_fov,
        -depth,
    );
    camera_transform.translation + camera_transform.rotation * camera_local_position
}

fn smoothstep01(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}
