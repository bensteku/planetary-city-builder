mod pipeline_warmup;
use super::interstellar_view::{
    INTERSTELLAR_OVERLAY_RENDER_LAYER, InterstellarViewState,
    SYSTEM_OCCLUDED_ANNOTATION_RENDER_LAYER, SYSTEM_OCCLUSION_PROXY_RENDER_LAYER,
};
use super::{
    interstellar_view::INTERSTELLAR_RENDER_LAYER, navigation::vertical_fov, state::SystemCamera,
};
use crate::presentation::actions::PresentationViewMode;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::{camera::CameraOutputMode, render::render_resource::BlendState};
use bevy::{camera::visibility::RenderLayers, gizmos::config::GizmoConfigStore, prelude::*};
pub(in crate::presentation::scene) use pipeline_warmup::OverlayPipelineWarmupSignal;
use pipeline_warmup::update_interstellar_overlay_pipeline_warmup;

pub(super) const SYSTEM_OVERLAY_LAYER: usize = 1;
/// Kept separate so transition orbit guides use the source-view camera during handoff.
const TRANSITION_ORBIT_GIZMO_LAYER: usize = 4;

#[derive(Component)]
pub(in crate::presentation) struct SystemGizmoOverlayCamera;

#[derive(Component)]
pub(super) struct SystemOccludedAnnotationCamera;

/// Keeps system-space orbit gizmos on the system camera while the main overlay uses starfield space.
#[derive(Component)]
pub(super) struct TransitionOrbitGizmoCamera;

#[derive(Default, Reflect, GizmoConfigGroup)]
pub(super) struct SystemOccludedGizmoConfig;

#[derive(Default, Reflect, GizmoConfigGroup)]
pub(super) struct TransitionOrbitGizmoConfig;

pub(super) struct SystemGizmoOverlayPlugin;

impl Plugin for SystemGizmoOverlayPlugin {
    fn build(&self, app: &mut App) {
        let overlay_warmup = OverlayPipelineWarmupSignal::new(app.get_sub_app(RenderApp).is_none());
        app.insert_resource(overlay_warmup.clone());
        app.init_gizmo_group::<SystemOccludedGizmoConfig>();
        if let Some(mut gizmo_configs) = app.world_mut().get_resource_mut::<GizmoConfigStore>()
            && let Some((config, _)) = gizmo_configs.get_config_mut::<SystemOccludedGizmoConfig>()
        {
            config.render_layers = RenderLayers::layer(SYSTEM_OCCLUDED_ANNOTATION_RENDER_LAYER);
        }
        app.init_gizmo_group::<TransitionOrbitGizmoConfig>();
        if let Some(mut gizmo_configs) = app.world_mut().get_resource_mut::<GizmoConfigStore>()
            && let Some((config, _)) = gizmo_configs.get_config_mut::<TransitionOrbitGizmoConfig>()
        {
            config.render_layers = RenderLayers::layer(TRANSITION_ORBIT_GIZMO_LAYER);
        }

        app.add_systems(
            Update,
            synchronize_overlay_camera
                .after(super::navigation::update_navigation_camera)
                .before(super::interstellar_view::update_locked_system_indicator),
        );

        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.insert_resource(overlay_warmup);
            render_app.add_systems(
                Render,
                update_interstellar_overlay_pipeline_warmup.in_set(RenderSystems::Cleanup),
            );
        }
    }
}

pub(super) fn spawn_camera(commands: &mut Commands, projection: &Projection, transform: Transform) {
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 2,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        projection.clone(),
        transform,
        RenderLayers::layer(SYSTEM_OVERLAY_LAYER),
        SystemGizmoOverlayCamera,
    ));
}

pub(super) fn spawn_occluded_annotation_camera(
    commands: &mut Commands,
    projection: &Projection,
    transform: Transform,
) {
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 1,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        projection.clone(),
        transform,
        RenderLayers::layer(SYSTEM_OCCLUDED_ANNOTATION_RENDER_LAYER)
            .with(SYSTEM_OCCLUSION_PROXY_RENDER_LAYER),
        SystemOccludedAnnotationCamera,
    ));
}

pub(super) fn spawn_transition_orbit_camera(
    commands: &mut Commands,
    projection: &Projection,
    transform: Transform,
) {
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: 3,
            is_active: false,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            ..default()
        },
        projection.clone(),
        transform,
        RenderLayers::layer(TRANSITION_ORBIT_GIZMO_LAYER),
        TransitionOrbitGizmoCamera,
    ));
}

pub(super) fn synchronize_overlay_camera(
    system_camera: Single<
        (&Camera, &Transform, &Projection),
        (
            With<SystemCamera>,
            Without<SystemGizmoOverlayCamera>,
            Without<SystemOccludedAnnotationCamera>,
            Without<TransitionOrbitGizmoCamera>,
        ),
    >,
    overlay_camera: Single<
        (
            &mut Camera,
            &mut Transform,
            &mut Projection,
            &mut RenderLayers,
        ),
        (
            With<SystemGizmoOverlayCamera>,
            Without<SystemCamera>,
            Without<SystemOccludedAnnotationCamera>,
            Without<TransitionOrbitGizmoCamera>,
        ),
    >,
    occluded_camera: Single<
        (
            &mut Camera,
            &mut Transform,
            &mut Projection,
            &mut RenderLayers,
        ),
        (
            With<SystemOccludedAnnotationCamera>,
            Without<SystemCamera>,
            Without<SystemGizmoOverlayCamera>,
            Without<TransitionOrbitGizmoCamera>,
        ),
    >,
    transition_orbit_camera: Single<
        (
            &mut Camera,
            &mut Transform,
            &mut Projection,
            &mut RenderLayers,
        ),
        (
            With<TransitionOrbitGizmoCamera>,
            Without<SystemCamera>,
            Without<SystemGizmoOverlayCamera>,
            Without<SystemOccludedAnnotationCamera>,
        ),
    >,
    mut view_state: ResMut<InterstellarViewState>,
    overlay_warmup: Res<OverlayPipelineWarmupSignal>,
) {
    let (system_camera, system_transform, system_projection) = system_camera.into_inner();
    let (mut camera, mut transform, mut projection, mut render_layers) =
        overlay_camera.into_inner();
    let (
        mut occluded_camera,
        mut occluded_transform,
        mut occluded_projection,
        mut occluded_render_layers,
    ) = occluded_camera.into_inner();
    let (mut orbit_camera, mut orbit_transform, mut orbit_projection, mut orbit_render_layers) =
        transition_orbit_camera.into_inner();
    let viewport = system_camera
        .physical_viewport_size()
        .unwrap_or(UVec2::new(1280, 720));
    let fov = vertical_fov(system_projection);
    let aspect_ratio = viewport.x.max(1) as f32 / viewport.y.max(1) as f32;
    let source_view = view_state.source_camera_view(fov, aspect_ratio);
    let prewarming =
        source_view.is_none() && view_state.is_interstellar() && !overlay_warmup.is_ready();
    camera.output_mode = if prewarming {
        CameraOutputMode::Skip
    } else {
        CameraOutputMode::Write {
            blend_state: Some(BlendState::ALPHA_BLENDING),
            clear_color: ClearColorConfig::None,
        }
    };

    *occluded_transform = *system_transform;
    *occluded_projection = system_projection.clone();
    *occluded_render_layers = RenderLayers::layer(SYSTEM_OCCLUDED_ANNOTATION_RENDER_LAYER)
        .with(SYSTEM_OCCLUSION_PROXY_RENDER_LAYER);
    occluded_camera.is_active =
        view_state.mode == PresentationViewMode::System && source_view.is_none();

    *orbit_transform = *system_transform;
    *orbit_projection = system_projection.clone();
    *orbit_render_layers = RenderLayers::layer(TRANSITION_ORBIT_GIZMO_LAYER);
    orbit_camera.is_active = source_view.is_some();
    let overlay_layer = if let Some((source_transform, source_far_plane)) = source_view {
        *transform = source_transform;
        let mut source_projection = system_projection.clone();
        if let Projection::Perspective(perspective) = &mut source_projection {
            perspective.near = 0.1;
            perspective.far = source_far_plane.max(100.0);
        }
        *projection = source_projection;
        RenderLayers::layer(INTERSTELLAR_RENDER_LAYER).with(INTERSTELLAR_OVERLAY_RENDER_LAYER)
    } else if prewarming {
        *transform = *system_transform;
        *projection = system_projection.clone();
        RenderLayers::layer(INTERSTELLAR_RENDER_LAYER).with(INTERSTELLAR_OVERLAY_RENDER_LAYER)
    } else {
        *transform = *system_transform;
        *projection = system_projection.clone();
        let layer = match view_state.mode {
            PresentationViewMode::System => SYSTEM_OVERLAY_LAYER,
            PresentationViewMode::Interstellar => INTERSTELLAR_OVERLAY_RENDER_LAYER,
        };
        RenderLayers::layer(layer)
    };
    camera.is_active = true;
    *render_layers = overlay_layer;
}
