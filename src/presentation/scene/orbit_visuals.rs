use super::{
    appearance::solar_luminous_power_lm,
    geometry::{
        orbit_color, orbit_line_segment_count, orbit_path_points, projected_orbit_radius_px,
    },
    navigation::vertical_fov,
    ring_aware_orbits::moon_orbit_mapping,
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle, StarLight},
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord};
use bevy::prelude::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_orbit_visuals(
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    presentation: Res<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut star_lights: Query<(&StarLight, &mut Transform, &mut PointLight)>,
    mut gizmos: Gizmos,
) {
    let (camera, _, projection) = *camera;
    let viewport_height = camera
        .physical_viewport_size()
        .map_or_else(
            || UVec2::new(window.physical_width(), window.physical_height()),
            |size| size,
        )
        .y as f32;
    let vertical_fov_rad = vertical_fov(projection);
    let camera_position = navigation.pose.transform().translation;
    let focused_body_id = matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    )
    .then_some(navigation.selected_body)
    .flatten();
    let local_host_index = presentation.minor_body_local_view.and_then(|view| {
        presentation
            .bodies
            .iter()
            .position(|body| body.body_id == view.host_id)
    });

    for index in 0..presentation.bodies.len() {
        let body_link = &presentation.bodies[index];
        if presentation.minor_body_local_view.is_some()
            && body_link.parent_index != local_host_index
        {
            continue;
        }
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(orbit) = body.orbit else {
            continue;
        };
        let is_moon = matches!(
            body.kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        );
        let preserves_focused_moon_context = display_scale.mode() == ScaleMode::Adaptive
            && is_moon
            && (focused_body_id == Some(body_link.body_id)
                || focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id)));
        let body_orbit_blend = if preserves_focused_moon_context {
            0.0
        } else {
            display_scale.blend()
        };
        let presentation_radius = body_link.presentation_radius;
        let (parent_presentation_radius, parent_position, mapping_kind, orbit_display_scale) =
            if let Some(parent_index) = body_link.parent_index {
                let parent_link = &presentation.bodies[parent_index];
                let parent_display_radius = presentation.display_radii[parent_index];
                let (parent_orbit_radius, orbit_scale) = if is_moon
                    && let Ok(parent_body) = body_records.get(parent_link.domain_entity)
                {
                    moon_orbit_mapping(
                        &display_scale,
                        body,
                        parent_body,
                        parent_link.presentation_radius,
                        parent_display_radius,
                        presentation_radius,
                        body_orbit_blend,
                    )
                } else {
                    (parent_link.presentation_radius, 1.0)
                };
                (
                    parent_orbit_radius,
                    presentation.display_positions[parent_index],
                    body_link.kind,
                    orbit_scale,
                )
            } else if let Some(parent_frame_index) = body_link.parent_frame_index {
                (
                    0.0,
                    presentation.frame_display_positions[parent_frame_index],
                    if body.kind == BodyKind::Star {
                        BodyKind::RockyPlanet
                    } else {
                        body_link.kind
                    },
                    1.0,
                )
            } else {
                (0.0, Vec3::ZERO, body_link.kind, 1.0)
            };
        let projected_orbit_radius_px = projected_orbit_radius_px(
            body_link.local_orbit_bound,
            parent_position,
            camera_position,
            viewport_height,
            vertical_fov_rad,
        );
        let segment_count = orbit_line_segment_count(projected_orbit_radius_px, orbit.eccentricity);
        gizmos.linestrip(
            orbit_path_points(
                orbit,
                *display_scale,
                mapping_kind,
                parent_presentation_radius,
                presentation_radius,
                body_orbit_blend,
                segment_count,
            )
            .map(|point| point * orbit_display_scale)
            .map(|point| {
                let context_spacing_scale = if is_moon {
                    1.0
                } else {
                    display_scale.adaptive_context_spacing_scale()
                };
                parent_position + point * context_spacing_scale
            }),
            orbit_color(body_link.kind),
        );
    }

    for (star_light, mut transform, mut light) in &mut star_lights {
        let Some(body_index) = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == star_light.body_id)
        else {
            continue;
        };
        transform.translation = presentation.display_positions[body_index];
        if let Some(record) = presentation
            .bodies
            .get(body_index)
            .and_then(|body| body_records.get(body.domain_entity).ok())
            && let Some(luminosity_w) = record.luminosity_w
        {
            light.intensity = solar_luminous_power_lm(luminosity_w);
        }
    }
}
