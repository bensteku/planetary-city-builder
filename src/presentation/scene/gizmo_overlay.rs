use super::state::SystemCamera;
use bevy::{camera::CameraOutputMode, render::render_resource::BlendState};
use bevy::{camera::visibility::RenderLayers, gizmos::config::GizmoConfigStore, prelude::*};

pub(super) const SYSTEM_OVERLAY_LAYER: usize = 1;

#[derive(Component)]
pub(super) struct SystemGizmoOverlayCamera;

#[derive(Default, Reflect, GizmoConfigGroup)]
pub(super) struct SystemOverlayGizmoConfig;

pub(super) struct SystemGizmoOverlayPlugin;

impl Plugin for SystemGizmoOverlayPlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<SystemOverlayGizmoConfig>();
        if let Some(mut gizmo_configs) = app.world_mut().get_resource_mut::<GizmoConfigStore>()
            && let Some((config, _)) = gizmo_configs.get_config_mut::<SystemOverlayGizmoConfig>()
        {
            config.render_layers = RenderLayers::layer(SYSTEM_OVERLAY_LAYER);
        }

        app.add_systems(
            PostUpdate,
            synchronize_overlay_projection.after(TransformSystems::Propagate),
        );
    }
}

pub(super) fn spawn_camera(commands: &mut Commands, parent: Entity, projection: &Projection) {
    let overlay_camera = commands
        .spawn((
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
            RenderLayers::layer(SYSTEM_OVERLAY_LAYER),
            SystemGizmoOverlayCamera,
        ))
        .id();
    commands.entity(parent).add_child(overlay_camera);
}

fn synchronize_overlay_projection(
    system_camera: Single<&Projection, (With<SystemCamera>, Without<SystemGizmoOverlayCamera>)>,
    overlay_camera: Single<
        &mut Projection,
        (With<SystemGizmoOverlayCamera>, Without<SystemCamera>),
    >,
) {
    *overlay_camera.into_inner() = system_camera.into_inner().clone();
}
