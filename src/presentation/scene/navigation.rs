use super::{
    camera_aim::{body_system_display_position, camera_transform},
    ring_aware_orbits::moon_orbit_mapping,
    state::{
        MutableSceneCamera, MutableSelectionIndicator, PresentationState, PrimaryWindowSingle,
        SceneCameraSingle, SelectionIndicator, UiOverlayState,
    },
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{
        CameraPose, FocusTarget, NavigationMode, NavigationState, PickCandidate,
        overview_initial_distance, overview_max_distance,
    },
};
use crate::universe::{BodyId, BodyKind, BodyRecord};
use bevy::math::DVec3;
use bevy::prelude::*;

pub(in crate::presentation::scene) fn body_candidates(
    presentation: &PresentationState,
) -> impl Iterator<Item = PickCandidate> + Clone + '_ {
    presentation
        .bodies
        .iter()
        .zip(presentation.display_positions.iter())
        .zip(presentation.display_radii.iter())
        .map(|((body, center), radius)| PickCandidate {
            body_id: body.body_id,
            center: *center,
            radius: *radius,
        })
}

pub(super) fn focused_minor_body_id(
    navigation: &NavigationState,
    presentation: &PresentationState,
) -> Option<BodyId> {
    if !matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    ) {
        return None;
    }
    let body_id = navigation.selected_body?;
    presentation
        .bodies
        .iter()
        .find(|body| body.body_id == body_id && body.kind == BodyKind::MinorMoon)
        .map(|body| body.body_id)
}

pub(in crate::presentation::scene) fn advance_navigation_state(
    time: Res<Time<Real>>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    mut navigation: ResMut<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
) {
    let (camera, _, projection) = *camera;
    let anchor_position = navigation_anchor_position(&navigation, &presentation, &body_records);
    navigation.update_overview_target_for_system(presentation.system_pan_radius);
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    if !presentation.bodies.is_empty() && navigation.needs_initial_overview_fit() {
        let maximum_distance = overview_max_distance(
            presentation.system_pan_radius,
            navigation.pose.target,
            vertical_fov(projection),
            viewport.as_vec2(),
        );
        let initial_distance = overview_initial_distance(
            presentation.system_pan_radius,
            navigation.pose.target,
            vertical_fov(projection),
            viewport.as_vec2(),
        );
        navigation.initialize_overview_distance(initial_distance, maximum_distance);
    }
    navigation.advance(time.delta_secs(), anchor_position);
    let maximum_distance = overview_max_distance(
        presentation.system_pan_radius,
        navigation.pose.target,
        vertical_fov(projection),
        viewport.as_vec2(),
    );
    navigation.update_overview_max_distance(maximum_distance, time.delta_secs());
    presentation.render_frame.camera_local_transform = camera_transform(&navigation, &presentation);
}

fn set_selection_indicator_visible(
    indicator: &SelectionIndicator,
    gizmo: &mut Gizmo,
    visibility: &mut Visibility,
    visible: bool,
) {
    let target_handle = if visible {
        &indicator.visible_handle
    } else {
        &indicator.hidden_handle
    };
    if gizmo.handle.id() != target_handle.id() {
        gizmo.handle = target_handle.clone();
    }
    *visibility = if visible {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

pub(in crate::presentation::scene) fn update_navigation_camera(
    mut navigation: ResMut<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut camera: MutableSceneCamera,
    mut selection_indicator: MutableSelectionIndicator,
    ui_overlays: Res<UiOverlayState>,
) {
    let (camera, transform, projection) = &mut *camera;
    let camera = *camera;
    let active_camera_transform = camera_transform(&navigation, &presentation);
    presentation.render_frame.camera_local_transform = active_camera_transform;
    **transform = active_camera_transform;
    if let Projection::Perspective(perspective) = &mut **projection {
        let is_minor_body_closeup = presentation.minor_body_closeup.is_some();
        let near_floor = if is_minor_body_closeup {
            1.0e-12
        } else {
            1.0e-5
        };
        perspective.near = (navigation.pose.distance * 0.001).clamp(near_floor, 0.1);
        let camera_position = active_camera_transform.translation;
        let minimum_far = if is_minor_body_closeup { 1.0e-5 } else { 512.0 };
        let far_margin = if is_minor_body_closeup { 0.01 } else { 32.0 };
        let farthest_depth = required_far_plane(
            camera_position,
            active_camera_transform.forward().as_vec3(),
            &presentation.display_positions,
            &presentation.display_radii,
            minimum_far,
            far_margin,
        );
        perspective.far = if is_minor_body_closeup {
            farthest_depth.min(1_000_000.0)
        } else {
            farthest_depth
        };
    }

    let (indicator_transform, indicator_visibility, indicator_gizmo, indicator) =
        &mut *selection_indicator;
    if !ui_overlays.visible {
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    }
    let Some(selected_body_id) = navigation.selected_body else {
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    };
    let Some(selected_index) = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == selected_body_id)
    else {
        if navigation.mode == NavigationMode::Overview {
            navigation.clear_selection();
        }
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    };
    let selected_body = &presentation.bodies[selected_index];
    if body_records.get(selected_body.domain_entity).is_err() {
        if navigation.mode == NavigationMode::Overview {
            navigation.clear_selection();
        }
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    }
    let Some(&selected_position) = presentation.display_positions.get(selected_index) else {
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    };

    set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, true);
    indicator_transform.translation = selected_position;
    indicator_transform.rotation = active_camera_transform.rotation;
    let camera_position = active_camera_transform.translation;
    let depth = camera_position.distance(selected_position).max(
        if presentation.minor_body_closeup.is_some() {
            1.0e-12
        } else {
            0.05
        },
    );
    let logical_viewport_height = camera.logical_viewport_size().map_or(720.0, |size| size.y);
    let minimum_radius =
        8.0 * 2.0 * depth * (std::f32::consts::FRAC_PI_4 * 0.5).tan() / logical_viewport_height;
    let Some(&selected_body_radius) = presentation.display_radii.get(selected_index) else {
        **indicator_visibility = Visibility::Hidden;
        return;
    };
    let radius = (selected_body_radius * 1.6).max(minimum_radius);
    indicator_transform.scale = Vec3::splat(radius);
}

fn required_far_plane(
    camera_position: Vec3,
    camera_forward: Vec3,
    body_positions: &[Vec3],
    body_radii: &[f32],
    minimum_far: f32,
    margin: f32,
) -> f32 {
    body_positions
        .iter()
        .copied()
        .zip(body_radii.iter().copied())
        .filter_map(|(position, radius)| {
            let depth = (position - camera_position).dot(camera_forward);
            let far_edge = depth + radius;
            (depth.is_finite() && radius.is_finite() && radius >= 0.0 && far_edge > 0.0)
                .then_some(far_edge + margin)
        })
        .fold(minimum_far, f32::max)
}

pub(in crate::presentation::scene) fn navigation_anchor_position(
    navigation: &NavigationState,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<DVec3> {
    let body_id = navigation
        .transition_body()
        .or_else(|| navigation.focused_body())?;
    system_display_position_for_body(body_id, presentation, body_records)?;
    let anchor_id = navigation
        .transition_anchor()
        .or_else(|| navigation.focused_anchor())?;
    system_display_position_for_body(anchor_id, presentation, body_records)
}

#[cfg(test)]
mod projection_tests {
    use super::required_far_plane;
    use bevy::math::Vec3;

    #[test]
    fn far_plane_tracks_forward_depth_beyond_the_old_ordinary_view_cap() {
        let far = required_far_plane(
            Vec3::ZERO,
            -Vec3::Z,
            &[Vec3::new(0.0, 0.0, -9_260_000.0)],
            &[1.0],
            512.0,
            32.0,
        );

        assert_eq!(far, 9_260_033.0);
    }

    #[test]
    fn bodies_behind_the_camera_do_not_expand_the_far_plane() {
        let far = required_far_plane(
            Vec3::ZERO,
            -Vec3::Z,
            &[Vec3::new(0.0, 0.0, 1_000_000.0)],
            &[10.0],
            512.0,
            32.0,
        );

        assert_eq!(far, 512.0);
    }
}

fn system_display_position_for_body(
    body_id: BodyId,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<DVec3> {
    let index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    let body = presentation.bodies.get(index)?;
    body_records.get(body.domain_entity).ok()?;
    body_system_display_position(body_id, presentation)
}

#[derive(Clone, Copy)]
pub(in crate::presentation::scene) struct FocusFrame {
    pub(in crate::presentation::scene) elapsed_seconds: f64,
    pub(in crate::presentation::scene) viewport_size: Vec2,
    pub(in crate::presentation::scene) vertical_fov_rad: f32,
}

pub(in crate::presentation::scene) fn retarget_focused_body_for_scale_mode(
    navigation: &mut NavigationState,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    frame: FocusFrame,
) {
    if !matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    ) {
        return;
    }
    let Some(body_id) = navigation.selected_body else {
        return;
    };
    if let Some(target) = focus_target_for_body(
        body_id,
        navigation.pose,
        display_scale,
        presentation,
        body_records,
        frame,
    ) {
        navigation.start_focus(target);
    }
}

pub(in crate::presentation::scene) fn focus_target_for_body(
    body_id: BodyId,
    current_pose: CameraPose,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    frame: FocusFrame,
) -> Option<FocusTarget> {
    let FocusFrame {
        elapsed_seconds,
        viewport_size,
        vertical_fov_rad,
    } = frame;
    let body_index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    let body_link = presentation.bodies.get(body_index)?;
    let body = body_records.get(body_link.domain_entity).ok()?;
    let focal_body_radius = display_scale.map_body_radius_blended(
        body.radius_m,
        body.kind,
        display_scale.focus_radius_blend(),
    );
    let max_view_fraction = display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
    let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
    let minimum_distance = focal_body_radius / (max_view_fraction * tangent_half_fov);

    let (anchor_body_id, distance, yaw_rad, pitch_rad) = match body.kind {
        BodyKind::MinorMoon => {
            let distance = (2.0 * focal_body_radius / (max_view_fraction * tangent_half_fov))
                .max(minimum_distance)
                .clamp(1.0e-12, 2_000.0);
            (
                body_id,
                distance,
                current_pose.yaw_rad,
                current_pose.pitch_rad,
            )
        }
        BodyKind::RockyMoon | BodyKind::IcyMoon => {
            let parent_body_id = body.parent?;
            let parent_index = presentation
                .bodies
                .iter()
                .position(|parent| parent.body_id == parent_body_id)?;
            let parent_link = presentation.bodies.get(parent_index)?;
            let parent = body_records.get(parent_link.domain_entity).ok()?;
            let orbit = body.orbit?;
            let orbit_blend = if display_scale.mode() == ScaleMode::Physical {
                1.0
            } else {
                0.0
            };
            let parent_relative_orbit = orbit
                .position_at_seconds(parent.mass_kg, body.mass_kg, elapsed_seconds)
                .ok()?;
            let parent_display_radius = presentation
                .display_radii
                .get(parent_index)
                .copied()
                .unwrap_or(parent_link.presentation_radius);
            let orbit_mapping = moon_orbit_mapping(
                &display_scale,
                body,
                parent,
                parent_link.presentation_radius,
                parent_display_radius,
                body_link.presentation_radius,
                orbit_blend,
            );
            let parent_to_moon = display_scale.map_orbital_offset_blended(
                parent_relative_orbit,
                body.kind,
                orbit_mapping.parent_display_radius,
                body_link.presentation_radius,
                orbit_blend,
            ) * orbit_mapping.orbit_display_scale
                * body_link.orbit_clearance_scale;
            let parent_radius = display_scale.map_body_radius_blended(
                parent.radius_m,
                parent.kind,
                display_scale.focus_radius_blend(),
            );
            let radial = parent_to_moon.try_normalize().unwrap_or(Vec3::X);
            let side = Vec3::new(-radial.y, radial.x, 0.0)
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let camera_offset_direction = (radial + side).try_normalize().unwrap_or(radial);
            let yaw_rad = camera_offset_direction.x.atan2(-camera_offset_direction.y);
            let pitch_rad = camera_offset_direction.z.asin();
            let view_pose = CameraPose {
                target: DVec3::ZERO,
                yaw_rad,
                pitch_rad,
                distance: 1.0,
            };
            let (screen_right, screen_up) = view_pose.screen_axes();

            // Keep the parent visible while framing the moon itself. The parent offset is
            // projected into the camera plane, so this stays correct for inclined orbits.
            let parent_from_moon = -parent_to_moon;
            let parent_forward_depth = parent_from_moon.dot(-camera_offset_direction);
            let parent_horizontal_offset = parent_from_moon.dot(screen_right).abs();
            let parent_vertical_offset = parent_from_moon.dot(screen_up).abs();
            let half_width_tangent = tangent_half_fov
                * if viewport_size.y > 0.0 {
                    viewport_size.x / viewport_size.y
                } else {
                    1.0
                };
            let required_parent_depth = ((parent_vertical_offset + parent_radius)
                / (max_view_fraction * tangent_half_fov))
                .max(
                    (parent_horizontal_offset + parent_radius)
                        / (max_view_fraction * half_width_tangent),
                );
            let distance = (required_parent_depth - parent_forward_depth)
                .max(minimum_distance)
                .clamp(1.0e-5, 2_000.0);

            (body_id, distance, yaw_rad, pitch_rad)
        }
        BodyKind::Star | BodyKind::RockyPlanet | BodyKind::GasGiant => {
            let distance = (focal_body_radius / (max_view_fraction * tangent_half_fov))
                .max(minimum_distance)
                .clamp(1.0e-5, 2_000.0);
            (
                body_id,
                distance,
                current_pose.yaw_rad,
                current_pose.pitch_rad,
            )
        }
    };

    Some(FocusTarget {
        body_id,
        anchor_body_id,
        target_offset: Vec3::ZERO,
        yaw_rad,
        pitch_rad,
        distance,
        minimum_distance,
    })
}

pub(in crate::presentation::scene) fn vertical_fov(projection: &Projection) -> f32 {
    match projection {
        Projection::Perspective(perspective) => perspective.fov,
        _ => std::f32::consts::FRAC_PI_4,
    }
}
