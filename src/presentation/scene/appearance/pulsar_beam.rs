use super::pulsar::NeutronStarPulsarProfile;
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const PULSAR_BEAM_SHADER_PATH: &str = "shaders/pulsar_beam.wesl";

pub(in crate::presentation::scene) type PulsarBeamMaterial =
    ExtendedMaterial<StandardMaterial, PulsarBeamExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct PulsarBeamExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: PulsarBeamUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub(in crate::presentation::scene) struct PulsarBeamUniform {
    /// Spin and magnetic axes in the same body-local frame used by the pulsar surface.
    pub(in crate::presentation::scene) axes: [Vec4; 2],
    /// Current rotation phase, signed angular rate, maximum propagation delay and phase drift.
    pub(in crate::presentation::scene) timing: Vec4,
    /// Beam half-angle, rendered extent and source radius in display units, and visibility.
    pub(in crate::presentation::scene) beam: Vec4,
    /// Stable seed and visibility treatment marker.
    pub(in crate::presentation::scene) identity: UVec4,
}

impl Default for PulsarBeamUniform {
    fn default() -> Self {
        Self {
            axes: [Vec4::Z, Vec4::Z],
            timing: Vec4::ZERO,
            beam: Vec4::ZERO,
            identity: UVec4::ZERO,
        }
    }
}

impl PulsarBeamUniform {
    fn from_profile(
        profile: NeutronStarPulsarProfile,
        profile_seed: u64,
        elapsed_seconds: f64,
        beam_length_display_units: f32,
        star_radius_display_units: f32,
    ) -> Self {
        let period = profile.presentation_spin_period_simulation_s;
        let signed_angular_rate =
            std::f64::consts::TAU / period * profile.presentation_spin_direction;
        let elapsed_phase = elapsed_seconds.rem_euclid(period) * signed_angular_rate;
        let maximum_delay_seconds = period * profile.beam_max_phase_delay_periods;
        Self {
            axes: [
                profile.spin_axis_system.as_vec3().extend(0.0),
                profile.magnetic_axis_system_at_epoch.as_vec3().extend(0.0),
            ],
            timing: Vec4::new(
                elapsed_phase as f32,
                signed_angular_rate as f32,
                maximum_delay_seconds as f32,
                profile.beam_phase_offset_rad as f32,
            ),
            beam: Vec4::new(
                profile.beam_half_angle_rad as f32,
                beam_length_display_units,
                star_radius_display_units,
                profile.beam_visibility_strength,
            ),
            identity: UVec4::new(
                profile_seed as u32,
                (profile_seed >> 32) as u32,
                (profile.beam_visibility_strength > 0.4) as u32,
                profile.beam_irregularity_fraction.to_bits(),
            ),
        }
    }
}

impl MaterialExtension for PulsarBeamExtension {
    fn vertex_shader() -> ShaderRef {
        PULSAR_BEAM_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        PULSAR_BEAM_SHADER_PATH.into()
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

pub(in crate::presentation::scene) fn pulsar_beam_material(
    profile: NeutronStarPulsarProfile,
    profile_seed: u64,
    elapsed_seconds: f64,
    beam_length_display_units: f32,
    star_radius_display_units: f32,
) -> PulsarBeamMaterial {
    PulsarBeamMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: None,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: PulsarBeamExtension {
            params: PulsarBeamUniform::from_profile(
                profile,
                profile_seed,
                elapsed_seconds,
                beam_length_display_units,
                star_radius_display_units,
            ),
        },
    }
}

pub(in crate::presentation::scene) fn update_pulsar_beam_material(
    materials: &mut Assets<PulsarBeamMaterial>,
    handle: &Handle<PulsarBeamMaterial>,
    profile: NeutronStarPulsarProfile,
    profile_seed: u64,
    elapsed_seconds: f64,
    beam_length_display_units: f32,
    star_radius_display_units: f32,
) {
    let Some(mut material) = materials.get_mut(handle) else {
        return;
    };
    material.extension.params = PulsarBeamUniform::from_profile(
        profile,
        profile_seed,
        elapsed_seconds,
        beam_length_display_units,
        star_radius_display_units,
    );
}
