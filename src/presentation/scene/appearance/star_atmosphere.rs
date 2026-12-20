use super::{star::StarPresentationInput, star_surface::StarSurfaceUniform};
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use std::f64::consts::TAU;

const STAR_ATMOSPHERE_SHADER_PATH: &str = "shaders/star_atmosphere.wesl";

pub(in crate::presentation::scene) type StarAtmosphereMaterial =
    ExtendedMaterial<StandardMaterial, StarAtmosphereExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct StarAtmosphereExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: StarAtmosphereUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub(in crate::presentation::scene) struct StarAtmosphereUniform {
    /// Linear display tint for this star's atmosphere layer.
    pub(in crate::presentation::scene) color: Vec4,
    /// Wrapped bulk, filament and local activity phases.
    pub(in crate::presentation::scene) animation: Vec4,
    /// Loop layer marker, opacity gain and bounded vertex motion.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Stable star seed words.
    pub(in crate::presentation::scene) identity: UVec4,
    /// Seeded surface anchors and strengths used to build the shader-driven loops.
    pub(in crate::presentation::scene) active_centers: [Vec4; 5],
    pub(in crate::presentation::scene) active_profiles: [Vec4; 5],
}

impl Default for StarAtmosphereUniform {
    fn default() -> Self {
        Self {
            color: Vec4::ONE,
            animation: Vec4::ZERO,
            profile: Vec4::ZERO,
            identity: UVec4::ZERO,
            active_centers: [Vec4::ZERO; 5],
            active_profiles: [Vec4::ZERO; 5],
        }
    }
}

impl StarAtmosphereUniform {
    pub(in crate::presentation::scene) fn from_input(input: StarPresentationInput) -> Self {
        let source = Color::srgb(
            input.blackbody_color_srgb[0],
            input.blackbody_color_srgb[1],
            input.blackbody_color_srgb[2],
        )
        .to_linear();
        let source_rgb = Vec3::new(source.red, source.green, source.blue);
        let display_color = source_rgb.lerp(Vec3::ONE, 0.2);
        let opacity = 0.94;
        let vertex_motion = 0.035;
        let surface = StarSurfaceUniform::from_input(input);
        Self {
            color: display_color.extend(1.0),
            profile: Vec4::new(1.0, opacity, vertex_motion, 0.0),
            identity: UVec4::new(
                input.appearance_seed as u32,
                (input.appearance_seed >> 32) as u32,
                0,
                0,
            ),
            active_centers: surface.active_centers,
            active_profiles: surface.active_profiles,
            ..default()
        }
    }

    pub(in crate::presentation::scene) fn animation_for_elapsed_days(
        self,
        elapsed_days: f64,
    ) -> Vec4 {
        let phase = |rate: f64| {
            let angle = (elapsed_days * rate).rem_euclid(TAU);
            if angle.is_finite() { angle as f32 } else { 0.0 }
        };
        Vec4::new(phase(0.42), phase(2.7), phase(0.11), 0.0)
    }
}

impl MaterialExtension for StarAtmosphereExtension {
    fn vertex_shader() -> ShaderRef {
        STAR_ATMOSPHERE_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        STAR_ATMOSPHERE_SHADER_PATH.into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Add)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub(in crate::presentation::scene) fn star_atmosphere_material(
    input: StarPresentationInput,
) -> StarAtmosphereMaterial {
    StarAtmosphereMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            cull_mode: None,
            unlit: true,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: StarAtmosphereExtension {
            params: StarAtmosphereUniform::from_input(input),
        },
    }
}

pub(in crate::presentation::scene) fn update_star_atmosphere_material(
    materials: &mut Assets<StarAtmosphereMaterial>,
    handle: &Handle<StarAtmosphereMaterial>,
    input: StarPresentationInput,
    elapsed_days: f64,
) {
    let Some(mut material) = materials.get_mut(handle) else {
        return;
    };
    let params = &mut material.extension.params;
    let desired = StarAtmosphereUniform::from_input(input);
    if params.identity != desired.identity
        || params.color != desired.color
        || params.active_centers != desired.active_centers
        || params.active_profiles != desired.active_profiles
    {
        *params = desired;
    }
    params.animation = params.animation_for_elapsed_days(elapsed_days);
}
