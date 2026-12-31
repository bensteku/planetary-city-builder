use super::super::transition_blend::selected_system_marker_scale;
use super::{INTERSTELLAR_OVERLAY_RENDER_LAYER, InterstellarViewState};
use crate::presentation::{
    actions::PresentationViewMode,
    scene::{
        gizmo_overlay::SystemGizmoOverlayCamera,
        interstellar_placement::SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
        state::{PresentationState, SystemCamera, UiOverlayState},
    },
};
use bevy::{camera::visibility::RenderLayers, prelude::*};

mod transition;
use transition::blended_marker_center;

const LOCK_RING_ALPHA_STEPS: usize = 32;
/// Dimensionless multiplier from marker-envelope DU to lock-ring radius DU.
const LOCK_RING_ENVELOPE_SCALE: f32 = 2.0;
const LOCK_RING_MINIMUM_RADIUS_PX: f32 = 8.0;
const LOCK_RING_COLOR: (f32, f32, f32) = (1.0, 0.70, 0.12);

#[derive(Component)]
pub(in crate::presentation::scene) struct LockedSystemIndicator {
    alpha_handles: Vec<Handle<GizmoAsset>>,
    hidden_handle: Handle<GizmoAsset>,
}

pub(in crate::presentation::scene) fn spawn_locked_system_indicator(
    commands: &mut Commands,
    gizmo_assets: &mut Assets<GizmoAsset>,
) {
    let points = (0..=64)
        .map(|step| {
            let angle = std::f32::consts::TAU * step as f32 / 64.0;
            Vec3::new(angle.cos(), angle.sin(), 0.0)
        })
        .collect::<Vec<_>>();
    let alpha_handles = (1..=LOCK_RING_ALPHA_STEPS)
        .map(|step| {
            let alpha = step as f32 / LOCK_RING_ALPHA_STEPS as f32;
            let mut ring = GizmoAsset::new();
            ring.linestrip(
                points.iter().copied(),
                Color::srgba(
                    LOCK_RING_COLOR.0,
                    LOCK_RING_COLOR.1,
                    LOCK_RING_COLOR.2,
                    alpha,
                ),
            );
            gizmo_assets.add(ring)
        })
        .collect::<Vec<_>>();
    let hidden_handle = gizmo_assets.add(GizmoAsset::new());
    commands.spawn((
        Name::new("locked interstellar system indicator"),
        LockedSystemIndicator {
            alpha_handles,
            hidden_handle: hidden_handle.clone(),
        },
        Gizmo {
            handle: hidden_handle,
            line_config: GizmoLineConfig {
                width: 2.5,
                ..default()
            },
            depth_bias: -0.02,
        },
        RenderLayers::layer(INTERSTELLAR_OVERLAY_RENDER_LAYER),
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub(in crate::presentation::scene) fn update_locked_system_indicator(
    camera: Single<(&Camera, &Transform, &Projection), With<SystemGizmoOverlayCamera>>,
    system_camera: Single<
        (&Transform, &Projection),
        (With<SystemCamera>, Without<SystemGizmoOverlayCamera>),
    >,
    indicator: Single<
        (
            &mut Transform,
            &mut Visibility,
            &mut Gizmo,
            &LockedSystemIndicator,
        ),
        (Without<SystemCamera>, Without<SystemGizmoOverlayCamera>),
    >,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    ui_overlays: Res<UiOverlayState>,
) {
    let (mut transform, mut visibility, mut gizmo, indicator) = indicator.into_inner();
    let Some(lock) = view_state.system_lock() else {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    };
    let source_blend_progress = view_state.source_blend_progress();
    let source_view_active = source_blend_progress.is_some();
    if (view_state.mode != PresentationViewMode::Interstellar && !source_view_active)
        || !ui_overlays.mode.shows_selection_indicator()
        || lock.marker_opacity() <= 0.0
    {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    }
    let Some(marker) = view_state.marker_record(lock.system_id) else {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    };
    let Some(base_center) = view_state.marker_position_relative_to_catalog_center(lock.system_id)
    else {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    };
    let (camera, camera_transform, projection) = camera.into_inner();
    let Some(viewport_size) = camera.logical_viewport_size() else {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    };
    let center = if let Some(progress) = source_blend_progress {
        let (system_camera_transform, system_projection) = system_camera.into_inner();
        blended_marker_center(
            &view_state,
            marker,
            &presentation,
            *system_camera_transform,
            super::super::navigation::vertical_fov(system_projection),
            viewport_size,
            progress,
        )
        .unwrap_or(base_center)
    } else {
        base_center
    };
    let global_camera_transform = GlobalTransform::from(*camera_transform);
    if viewport_size.y <= 0.0
        || camera
            .world_to_viewport(&global_camera_transform, center)
            .is_err()
    {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    }
    let depth = (center - camera_transform.translation).dot(camera_transform.forward().as_vec3());
    if !depth.is_finite() || depth <= 0.0 {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    }
    let vertical_fov = super::super::navigation::vertical_fov(projection);
    let minimum_radius =
        LOCK_RING_MINIMUM_RADIUS_PX * 2.0 * depth * (vertical_fov * 0.5).tan() / viewport_size.y;
    let marker_radius =
        SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS as f32 * LOCK_RING_ENVELOPE_SCALE;
    transform.translation = center;
    transform.rotation = camera_transform.rotation;
    transform.scale = Vec3::splat(marker_radius.max(minimum_radius));

    let marker_fade = source_blend_progress.map_or(1.0, selected_system_marker_scale);
    let ring_opacity = lock.marker_opacity() * marker_fade;
    if ring_opacity <= 0.0 {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    }
    let alpha_step = (ring_opacity * LOCK_RING_ALPHA_STEPS as f32)
        .round()
        .clamp(0.0, LOCK_RING_ALPHA_STEPS as f32) as usize;
    if alpha_step == 0 {
        hide_indicator(&indicator.hidden_handle, &mut gizmo, &mut visibility);
        return;
    }
    let target_handle = &indicator.alpha_handles[alpha_step - 1];
    if gizmo.handle.id() != target_handle.id() {
        gizmo.handle = target_handle.clone();
    };
    *visibility = Visibility::Visible;
}

fn hide_indicator(
    hidden_handle: &Handle<GizmoAsset>,
    gizmo: &mut Gizmo,
    visibility: &mut Visibility,
) {
    if gizmo.handle.id() != hidden_handle.id() {
        gizmo.handle = hidden_handle.clone();
    }
    *visibility = Visibility::Hidden;
}
