use crate::universe::RingSystemProfile;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const RING_SHADER_PATH: &str = "shaders/ring_material.wesl";
pub(in crate::presentation::scene) const RING_PHASE_SAMPLE_COUNT: usize = 32;
const RING_PHASE_PACK_COUNT: usize = RING_PHASE_SAMPLE_COUNT / 4;

pub(in crate::presentation::scene) type RingDisplayMaterial =
    ExtendedMaterial<StandardMaterial, RingMaterialExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct RingMaterialExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: RingDisplayUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct RingDisplayUniform {
    pub(in crate::presentation::scene) position_transform: Vec4,
    /// Inner radius fraction, normal optical depth, roughness, clump strength.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Grain scale, facet slope, intermediate LOD, close LOD.
    pub(in crate::presentation::scene) detail: Vec4,
    pub(in crate::presentation::scene) lod: Vec4,
    /// Linear RGB profile color.
    pub(in crate::presentation::scene) color: Vec4,
    /// Phase-table quality, screen-space visibility, epoch phase, lighting gain.
    pub(in crate::presentation::scene) motion: Vec4,
    /// Low/high seed words and padding.
    pub(in crate::presentation::scene) seed: UVec4,
    pub(in crate::presentation::scene) basis_u: Vec4,
    pub(in crate::presentation::scene) basis_v: Vec4,
    pub(in crate::presentation::scene) basis_n: Vec4,
    pub(in crate::presentation::scene) gaps: [Vec4; 4],
    pub(in crate::presentation::scene) phase_samples: [Vec4; RING_PHASE_PACK_COUNT],
}

impl RingDisplayUniform {
    pub(in crate::presentation::scene) fn from_profile(profile: &RingSystemProfile) -> Self {
        let linear_color = Color::srgb(
            profile.color_srgb[0],
            profile.color_srgb[1],
            profile.color_srgb[2],
        )
        .to_linear();
        let mut gaps = [Vec4::ZERO; 4];
        for (target, gap) in gaps.iter_mut().zip(profile.gaps.iter().take(4)) {
            *target = Vec4::new(
                gap.inner_fraction,
                gap.outer_fraction,
                gap.residual_optical_depth,
                1.0,
            );
        }
        let seed = profile.seed;

        Self {
            position_transform: Vec4::new(1.0, 0.0, 0.0, 0.0),
            profile: Vec4::new(
                (profile.inner_radius_m / profile.outer_radius_m) as f32,
                profile.normal_optical_depth,
                profile.roughness,
                profile.clump_strength,
            ),
            detail: Vec4::new(
                profile.grain_scale_radial_fraction,
                profile.facet_slope_rad,
                0.0,
                0.0,
            ),
            lod: Vec4::ZERO,
            color: Vec4::new(linear_color.red, linear_color.green, linear_color.blue, 1.0),
            motion: Vec4::new(0.0, 1.0, 0.0, 1.0),
            seed: UVec4::new(seed as u32, (seed >> 32) as u32, profile.version, 0),
            basis_u: Vec4::X,
            basis_v: Vec4::Y,
            basis_n: Vec4::Z,
            gaps,
            phase_samples: [Vec4::ZERO; RING_PHASE_PACK_COUNT],
        }
    }
}

impl MaterialExtension for RingMaterialExtension {
    fn vertex_shader() -> ShaderRef {
        RING_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        RING_SHADER_PATH.into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Blend)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}
