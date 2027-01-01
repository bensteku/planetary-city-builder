use super::super::camera_aim::camera_transform;
use super::super::gizmo_overlay::OverlayPipelineWarmupSignal;
use super::super::interstellar_placement::SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS;
use super::super::interstellar_view::{
    INTERSTELLAR_OVERLAY_RENDER_LAYER, INTERSTELLAR_RENDER_LAYER, InterstellarViewState,
    SYSTEM_WORLD_RENDER_LAYER,
};
use super::super::state::{
    MutableSceneCamera, MutableSelectionIndicator, PresentationState, SelectionIndicator,
    UiOverlayState,
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    actions::PresentationViewMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

/// Dimensionless multiplier from marker-envelope DU to selection-ring radius DU.
const INTERSTELLAR_SELECTION_RING_ENVELOPE_SCALE: f32 = 1.6;
/// Dimensionless center-distance threshold for close-up compact-object near-plane precision.
const MANUAL_COMPACT_OBJECT_NEAR_PLANE_RADIUS_FACTOR: f32 = 2.0;

pub(in crate::presentation::scene) fn update_navigation_camera(
    time: Res<Time<Real>>,
    display_scale: Res<DisplayScale>,
    mut navigation: ResMut<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut camera: MutableSceneCamera,
    mut selection_indicator: MutableSelectionIndicator,
    ui_overlays: Res<UiOverlayState>,
    mut view_state: ResMut<InterstellarViewState>,
    overlay_warmup: Res<OverlayPipelineWarmupSignal>,
    mut camera_render_layers: Single<&mut RenderLayers, With<super::super::state::SystemCamera>>,
) {
    let (camera, transform, projection) = &mut *camera;
    let camera = *camera;
    if view_state.mode == PresentationViewMode::Interstellar {
        **camera_render_layers = if overlay_warmup.is_ready() {
            RenderLayers::layer(INTERSTELLAR_RENDER_LAYER)
        } else {
            RenderLayers::layer(INTERSTELLAR_RENDER_LAYER).with(INTERSTELLAR_OVERLAY_RENDER_LAYER)
        };
        let viewport = camera
            .physical_viewport_size()
            .unwrap_or_else(|| UVec2::new(1280, 720));
        let vertical_fov = match &**projection {
            Projection::Perspective(perspective) => perspective.fov,
            _ => std::f32::consts::FRAC_PI_4,
        };
        let aspect_ratio = viewport.x.max(1) as f32 / viewport.y.max(1) as f32;
        view_state.update_soft_acquisition_aim(
            &camera,
            camera
                .logical_viewport_size()
                .unwrap_or(Vec2::new(1280.0, 720.0)),
            time.delta_secs(),
            vertical_fov,
            aspect_ratio,
        );
        let (interstellar_transform, far_plane) =
            view_state.camera_transform(vertical_fov, aspect_ratio);
        presentation.render_frame.camera_local_transform = interstellar_transform;
        **transform = interstellar_transform;
        if let Projection::Perspective(perspective) = &mut **projection {
            perspective.near = 0.1;
            perspective.far = far_plane.max(100.0);
        }
        let (indicator_transform, indicator_visibility, indicator_gizmo, indicator) =
            &mut *selection_indicator;
        if !ui_overlays.mode.shows_selection_indicator() {
            set_selection_indicator_visible(
                indicator,
                indicator_gizmo,
                indicator_visibility,
                false,
            );
            return;
        }
        let Some(selected_position) =
            view_state.selected_marker_position_relative_to_catalog_center()
        else {
            set_selection_indicator_visible(
                indicator,
                indicator_gizmo,
                indicator_visibility,
                false,
            );
            return;
        };

        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, true);
        indicator_transform.translation = selected_position;
        indicator_transform.rotation = interstellar_transform.rotation;
        let depth = interstellar_transform
            .translation
            .distance(selected_position)
            .max(0.05);
        let logical_viewport_height = camera.logical_viewport_size().map_or(720.0, |size| size.y);
        let fov = match &**projection {
            Projection::Perspective(perspective) => perspective.fov,
            _ => std::f32::consts::FRAC_PI_4,
        };
        let minimum_radius =
            8.0 * 2.0 * depth * (fov * 0.5).tan() / logical_viewport_height.max(1.0);
        let marker_radius = SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS as f32
            * INTERSTELLAR_SELECTION_RING_ENVELOPE_SCALE;
        indicator_transform.scale = Vec3::splat(marker_radius.max(minimum_radius));
        return;
    }

    **camera_render_layers = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER);
    let overview_transform = camera_transform(&navigation, &presentation);
    let logical_viewport_size = camera
        .logical_viewport_size()
        .unwrap_or(Vec2::new(1280.0, 720.0));
    let vertical_fov_rad = match &**projection {
        Projection::Perspective(perspective) => perspective.fov,
        _ => std::f32::consts::FRAC_PI_4,
    };
    let system_lock = view_state.system_lock();
    let bridge_active = view_state.system_camera_bridge_active()
        || system_lock.is_some_and(|lock| lock.approach_progress > 0.0);
    let active_camera_transform = if bridge_active {
        system_lock
            .and_then(|lock| {
                view_state.system_camera_bridge_transform(
                    lock.approach_progress,
                    overview_transform,
                    &presentation,
                    vertical_fov_rad,
                    logical_viewport_size,
                )
            })
            .unwrap_or(overview_transform)
    } else {
        overview_transform
    };
    presentation.render_frame.camera_local_transform = active_camera_transform;
    **transform = active_camera_transform;
    if let Projection::Perspective(perspective) = &mut **projection {
        let is_minor_body_closeup = presentation.minor_body_closeup.is_some();
        let is_focused_compact_object = display_scale.mode_weight(ScaleMode::Physical) > 0.0
            && matches!(
                navigation.mode,
                NavigationMode::Focusing | NavigationMode::Focused
            )
            && navigation
                .selected_body
                .and_then(|body_id| {
                    presentation
                        .bodies
                        .iter()
                        .find(|body| body.body_id == body_id)
                })
                .is_some_and(|body| {
                    matches!(body.kind, BodyKind::WhiteDwarf | BodyKind::NeutronStar)
                });
        let is_manual_compact_object_closeup = display_scale.mode_weight(ScaleMode::Physical) > 0.0
            && presentation.bodies.iter().enumerate().any(|(index, body)| {
                if !matches!(body.kind, BodyKind::WhiteDwarf | BodyKind::NeutronStar) {
                    return false;
                }
                presentation
                    .display_positions
                    .get(index)
                    .zip(presentation.display_radii.get(index))
                    .is_some_and(|(position, radius)| {
                        active_camera_transform.translation.distance(*position)
                            <= radius * MANUAL_COMPACT_OBJECT_NEAR_PLANE_RADIUS_FACTOR
                    })
            });
        let near_floor = if is_minor_body_closeup {
            DisplayScale::MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS
        } else if is_focused_compact_object || is_manual_compact_object_closeup {
            1.0e-5
                + (DisplayScale::MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS - 1.0e-5)
                    * display_scale.mode_weight(ScaleMode::Physical)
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
    if view_state.source_blend_progress().is_some() {
        set_selection_indicator_visible(indicator, indicator_gizmo, indicator_visibility, false);
        return;
    }
    if !ui_overlays.mode.shows_selection_indicator() {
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
