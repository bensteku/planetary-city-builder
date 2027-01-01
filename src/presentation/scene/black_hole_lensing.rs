mod render;

use super::{
    interstellar_view::InterstellarViewState,
    navigation::vertical_fov,
    state::{PresentationState, PrimaryWindowSingle, SystemCamera},
};
use crate::universe::BodyKind;
use bevy::{
    core_pipeline::prepass::DepthPrepass,
    prelude::*,
    render::render_resource::ShaderType,
    render::{
        RenderApp,
        extract_component::{ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin},
    },
};

const SCREEN_LENS_RADIUS_FACTOR: f32 = 1.25;
const MAX_SCREEN_LENS_RADIUS_FACTOR: f32 = 0.38;
const MIN_SCREEN_LENS_RADIUS_FACTOR: f32 = 0.16;
/// Maximum lens radius in normalized viewport UV; 1.0 spans the viewport height.
const MAX_SCREEN_LENS_RADIUS_UV: f32 = 0.12;

/// Screen-space lens parameters. UV values use a top-left origin; depth is reversed-Z NDC.
#[derive(Component, Clone, Copy, Default, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub(super) struct BlackHoleLensingSettings {
    /// Center UV, Einstein-like radius in vertical UV units, and distortion strength.
    pub(super) lens: Vec4,
    /// Black-hole NDC depth, viewport aspect ratio, enabled flag, and dark-core radius in UV.
    pub(super) view: Vec4,
}

pub(super) struct BlackHoleLensingPlugin;

impl Plugin for BlackHoleLensingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractComponentPlugin::<BlackHoleLensingSettings>::default())
            .add_plugins(UniformComponentPlugin::<BlackHoleLensingSettings>::default())
            .add_systems(
                Update,
                update_settings
                    .after(super::navigation::update_navigation_camera)
                    .before(super::orbit_visuals::update_orbit_visuals),
            );

        render::configure(app);
    }
}

fn update_settings(
    mut commands: Commands,
    camera: Single<
        (
            Entity,
            &Camera,
            &Transform,
            &Projection,
            &mut BlackHoleLensingSettings,
            Has<DepthPrepass>,
        ),
        With<SystemCamera>,
    >,
    window: PrimaryWindowSingle,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
) {
    let (camera_entity, camera, camera_transform, projection, mut settings, has_depth_prepass) =
        camera.into_inner();
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    *settings = screen_lensing_settings(
        camera,
        *camera_transform,
        projection,
        viewport,
        &presentation,
        &view_state,
    );
    if settings.view.z < 0.5 {
        disable_depth_prepass(&mut commands, camera_entity, has_depth_prepass);
        return;
    }
    if !has_depth_prepass {
        commands.entity(camera_entity).insert(DepthPrepass);
    }
}

fn screen_lensing_settings(
    camera: &Camera,
    camera_transform: Transform,
    projection: &Projection,
    viewport: UVec2,
    presentation: &PresentationState,
    view_state: &InterstellarViewState,
) -> BlackHoleLensingSettings {
    if view_state.is_interstellar() {
        return BlackHoleLensingSettings::default();
    }
    if viewport.x == 0 || viewport.y == 0 {
        return BlackHoleLensingSettings::default();
    }
    let transition_active = view_state.transition_reveal_progress().is_some();
    let tangent_half_fov = (vertical_fov(projection) * 0.5).tan();
    if !tangent_half_fov.is_finite() || tangent_half_fov <= 0.0 {
        return BlackHoleLensingSettings::default();
    }

    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let clip_from_world = camera.clip_from_view()
        * Mat4::from(GlobalTransform::from(camera_transform).affine().inverse());

    let mut nearest_lens: Option<(f32, Vec4, f32, f32)> = None;
    for (index, body) in presentation.bodies.iter().enumerate() {
        if body.kind != BodyKind::BlackHole {
            continue;
        }
        let Some(disk) = &body.accretion_disk else {
            continue;
        };
        if !disk.profile.lensing_strength.is_finite() || disk.profile.lensing_strength <= 0.0 {
            continue;
        }
        let lensing_weight = view_state
            .accretion_disk_handoff_weight(body.body_id)
            .clamp(0.0, 1.0);
        if !lensing_weight.is_finite() || lensing_weight <= 0.0 {
            continue;
        }
        let Some(&center) = presentation.display_positions.get(index) else {
            continue;
        };
        let Some(&body_display_radius) = presentation.display_radii.get(index) else {
            continue;
        };
        let source_radius = body_display_radius
            * view_state.marker_matched_center_scale(
                body.body_id,
                body_display_radius,
                presentation,
            );
        let view_depth = (center - camera_position).dot(camera_forward);
        if !view_depth.is_finite() || view_depth <= 0.0 {
            continue;
        }

        let clip_center = clip_from_world * center.extend(1.0);
        if !clip_center.is_finite() || clip_center.w <= 0.0 {
            continue;
        }
        let ndc = clip_center.truncate() / clip_center.w;
        let screen_center = Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let outer_radius = view_state.accretion_disk_transition_outer_radius(
            body.body_id,
            disk.outer_radius_display_units,
            presentation,
        );
        let radius_factor = (disk.profile.shadow_radius_fraction.sqrt()
            * SCREEN_LENS_RADIUS_FACTOR)
            .clamp(MIN_SCREEN_LENS_RADIUS_FACTOR, MAX_SCREEN_LENS_RADIUS_FACTOR);
        // Camera-space display units per normalized vertical viewport UV at this depth.
        let projection_scale = view_depth * tangent_half_fov * 2.0;
        let full_lens_radius_uv =
            (outer_radius * radius_factor / projection_scale).min(MAX_SCREEN_LENS_RADIUS_UV);
        let lens_radius_uv = full_lens_radius_uv * lensing_weight;
        if !lens_radius_uv.is_finite() || lens_radius_uv <= 0.0 {
            continue;
        }
        if screen_center.x < -lens_radius_uv * 4.0
            || screen_center.x > 1.0 + lens_radius_uv * 4.0
            || screen_center.y < -lens_radius_uv * 4.0
            || screen_center.y > 1.0 + lens_radius_uv * 4.0
        {
            continue;
        }

        if nearest_lens.is_none_or(|(nearest_depth, _, _, _)| view_depth < nearest_depth) {
            let projected_shadow_radius =
                outer_radius * disk.profile.shadow_radius_fraction / projection_scale;
            let projected_body_radius = source_radius * 1.5 / projection_scale;
            let dark_core_radius_uv = projected_shadow_radius
                .max(projected_body_radius)
                .max(full_lens_radius_uv * 0.18)
                .min(full_lens_radius_uv * 0.35)
                * lensing_weight;
            nearest_lens = Some((
                view_depth,
                Vec4::new(
                    screen_center.x,
                    screen_center.y,
                    lens_radius_uv,
                    disk.profile.lensing_strength * lensing_weight,
                ),
                ndc.z,
                dark_core_radius_uv,
            ));
        }
    }

    let Some((_, lens, depth_ndc, dark_core_radius_uv)) = nearest_lens else {
        let transition_has_lens = transition_active
            && presentation.bodies.iter().any(|body| {
                body.kind == BodyKind::BlackHole
                    && body.accretion_disk.as_ref().is_some_and(|disk| {
                        disk.profile.lensing_strength.is_finite()
                            && disk.profile.lensing_strength > 0.0
                    })
            });
        if transition_has_lens {
            return BlackHoleLensingSettings {
                view: Vec4::new(0.0, viewport.x as f32 / viewport.y as f32, 1.0, 0.0),
                ..default()
            };
        }
        return BlackHoleLensingSettings::default();
    };
    BlackHoleLensingSettings {
        lens,
        view: Vec4::new(
            depth_ndc,
            viewport.x as f32 / viewport.y as f32,
            1.0,
            dark_core_radius_uv,
        ),
    }
}

fn disable_depth_prepass(commands: &mut Commands, camera_entity: Entity, has_depth_prepass: bool) {
    if has_depth_prepass {
        commands.entity(camera_entity).remove::<DepthPrepass>();
    }
}
