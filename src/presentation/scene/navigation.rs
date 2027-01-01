mod camera_update;

pub(in crate::presentation::scene) use camera_update::update_navigation_camera;

use super::{
    camera_aim::{body_system_display_position, camera_transform},
    ring_aware_orbits::moon_orbit_mapping,
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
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

pub(super) fn refresh_focused_zoom_minimum_distance(
    navigation: &mut NavigationState,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    vertical_fov_rad: f32,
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
    let Some(body_link) = presentation
        .bodies
        .iter()
        .find(|body| body.body_id == body_id)
    else {
        return;
    };
    let Ok(body) = body_records.get(body_link.domain_entity) else {
        return;
    };
    navigation.update_focused_zoom_minimum_distance(focus_minimum_distance(
        body,
        display_scale,
        vertical_fov_rad,
    ));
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
    let system_overview_radius = overview_system_radius(&presentation);
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    if !presentation.bodies.is_empty() && navigation.needs_initial_overview_fit() {
        let maximum_distance = overview_max_distance(
            system_overview_radius,
            navigation.pose.target,
            vertical_fov(projection),
            viewport.as_vec2(),
        );
        let initial_distance = overview_initial_distance(
            system_overview_radius,
            navigation.pose.target,
            vertical_fov(projection),
            viewport.as_vec2(),
        );
        navigation.initialize_overview_distance(initial_distance, maximum_distance);
    }
    navigation.advance(time.delta_secs(), anchor_position);
    let maximum_distance = overview_max_distance(
        system_overview_radius,
        navigation.pose.target,
        vertical_fov(projection),
        viewport.as_vec2(),
    );
    navigation.update_overview_max_distance(maximum_distance, time.delta_secs());
    presentation.render_frame.camera_local_transform = camera_transform(&navigation, &presentation);
}

/// Fit the overview to bodies legible at system scale; subpixel minor moons do not set the frame.
fn overview_system_radius(presentation: &PresentationState) -> f32 {
    presentation
        .bodies
        .iter()
        .enumerate()
        .filter(|(_, body)| body.kind != BodyKind::MinorMoon)
        .filter_map(|(index, _)| presentation.orbit_bounds.get(index).copied())
        .fold(0.0, f32::max)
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
    let minimum_distance = focus_minimum_distance(body, display_scale, vertical_fov_rad);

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
            let orbit_blend = display_scale.mode_weight(ScaleMode::Physical);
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
        BodyKind::Star
        | BodyKind::BrownDwarf
        | BodyKind::WhiteDwarf
        | BodyKind::NeutronStar
        | BodyKind::BlackHole
        | BodyKind::RockyPlanet
        | BodyKind::GasGiant => {
            let compact_object_physical_weight =
                if matches!(body.kind, BodyKind::WhiteDwarf | BodyKind::NeutronStar) {
                    display_scale.mode_weight(ScaleMode::Physical)
                } else {
                    0.0
                };
            let camera_distance_floor = 1.0e-5
                + (DisplayScale::MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS - 1.0e-5)
                    * compact_object_physical_weight;
            let distance = (focal_body_radius / (max_view_fraction * tangent_half_fov))
                .max(minimum_distance)
                .clamp(camera_distance_floor, 2_000.0);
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

fn focus_minimum_distance(
    body: &BodyRecord,
    display_scale: DisplayScale,
    vertical_fov_rad: f32,
) -> f32 {
    let focal_body_radius = display_scale.map_body_radius_blended(
        body.radius_m,
        body.kind,
        display_scale.focus_radius_blend(),
    );
    let max_view_fraction = display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
    let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
    // Adaptive minor moons shrink toward physical scale during close focus; interpolate that
    // endpoint into the camera floor along with the active scale profile.
    let adaptive_minor_radius =
        display_scale.map_body_radius_blended(body.radius_m, body.kind, 1.0);
    let adaptive_weight = if body.kind == BodyKind::MinorMoon {
        display_scale.mode_weight(ScaleMode::Adaptive)
    } else {
        0.0
    };
    let minimum_focal_radius = focal_body_radius.lerp(adaptive_minor_radius, adaptive_weight);
    minimum_focal_radius / (max_view_fraction * tangent_half_fov)
}

pub(in crate::presentation::scene) fn vertical_fov(projection: &Projection) -> f32 {
    match projection {
        Projection::Perspective(perspective) => perspective.fov,
        _ => std::f32::consts::FRAC_PI_4,
    }
}
