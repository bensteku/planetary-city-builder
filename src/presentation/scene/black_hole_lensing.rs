mod render;

use super::{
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

impl BlackHoleLensingSettings {
    /// Maps a desired post-effect UV to the source UV sampled by the black-hole pass.
    pub(super) fn source_uv_for_unwarped_overlay(self, uv: Vec2) -> Vec2 {
        let lens_radius = self.lens.z;
        let strength = self.lens.w;
        if self.view.z < 0.5 || strength <= 0.0 || lens_radius <= 0.0 {
            return uv;
        }

        let aspect = self.view.y.max(0.001);
        let uv_delta = Vec2::new((uv.x - self.lens.x) * aspect, uv.y - self.lens.y);
        let radius = uv_delta.length();
        let normalized_radius = radius / lens_radius;
        if normalized_radius >= 3.8 {
            return uv;
        }

        let direction = uv_delta / radius.max(lens_radius * 0.0001);
        let fade_amount = ((normalized_radius - 2.2) / (3.8 - 2.2)).clamp(0.0, 1.0);
        let edge_fade = 1.0 - fade_amount * fade_amount * (3.0 - 2.0 * fade_amount);
        let softened_radius = radius.max(lens_radius * 0.32);
        let deflection = (strength * lens_radius * lens_radius / softened_radius * edge_fade)
            .min(lens_radius * 1.6);
        let source_radius = radius - deflection;
        Vec2::new(
            self.lens.x + direction.x * source_radius / aspect,
            self.lens.y + direction.y * source_radius,
        )
        .clamp(Vec2::ZERO, Vec2::ONE)
    }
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
    );
    if settings.view.z < 0.5 {
        disable_depth_prepass(&mut commands, camera_entity, has_depth_prepass);
        return;
    }
    if !has_depth_prepass {
        commands.entity(camera_entity).insert(DepthPrepass);
    }
}

pub(super) fn screen_lensing_settings(
    camera: &Camera,
    camera_transform: Transform,
    projection: &Projection,
    viewport: UVec2,
    presentation: &PresentationState,
) -> BlackHoleLensingSettings {
    if viewport.x == 0 || viewport.y == 0 {
        return BlackHoleLensingSettings::default();
    }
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
        let Some(&center) = presentation.display_positions.get(index) else {
            continue;
        };
        let Some(&source_radius) = presentation.display_radii.get(index) else {
            continue;
        };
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
        let outer_radius = disk.outer_radius_display_units;
        let radius_factor = (disk.profile.shadow_radius_fraction.sqrt()
            * SCREEN_LENS_RADIUS_FACTOR)
            .clamp(MIN_SCREEN_LENS_RADIUS_FACTOR, MAX_SCREEN_LENS_RADIUS_FACTOR);
        // Camera-space display units per normalized vertical viewport UV at this depth.
        let projection_scale = view_depth * tangent_half_fov * 2.0;
        let lens_radius_uv =
            (outer_radius * radius_factor / projection_scale).min(MAX_SCREEN_LENS_RADIUS_UV);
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
                .max(lens_radius_uv * 0.18)
                .min(lens_radius_uv * 0.35);
            nearest_lens = Some((
                view_depth,
                Vec4::new(
                    screen_center.x,
                    screen_center.y,
                    lens_radius_uv,
                    disk.profile.lensing_strength,
                ),
                ndc.z,
                dark_core_radius_uv,
            ));
        }
    }

    let Some((_, lens, depth_ndc, dark_core_radius_uv)) = nearest_lens else {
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
