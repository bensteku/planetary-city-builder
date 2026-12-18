use crate::universe::{MAX_STARS, RingSystemProfile};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const RING_SHADER_PATH: &str = "shaders/ring_material.wesl";
pub(in crate::presentation::scene) const RING_PHASE_SAMPLE_COUNT: usize = 1024;
const RING_PHASE_PACK_COUNT: usize = RING_PHASE_SAMPLE_COUNT / 4;
pub(in crate::presentation::scene) const RING_GRAIN_SPACING_SCALE: f32 = 0.42;
pub(in crate::presentation::scene) const RING_PARTICLE_DIAMETER_SCALE: f32 = 0.90;
/// Numerical divide-by-zero guard in display units, mirrored in `ring_material.wesl`.
pub(in crate::presentation::scene) const RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS: f32 = 1.0e-12;
/// Per-ring GPU work budget. All moon candidates are evaluated on the CPU; each frame, the
/// candidates with the most relevant visible wake support fill these shader slots.
pub(in crate::presentation) const RING_MOON_WAKE_SHADER_SLOTS: usize = 8;
pub(in crate::presentation) const RING_MOON_WAKE_PATCH_SLOTS: usize =
    RING_MOON_WAKE_SHADER_SLOTS * 2;
pub(in crate::presentation::scene) const RING_GAP_PARTICLE_OCCUPANCY_FLOOR: f32 = 0.025;
pub(in crate::presentation::scene) const RING_GAP_PARTICLE_VISIBILITY_FLOOR: f32 = 0.30;

pub(in crate::presentation::scene) type RingDisplayMaterial =
    ExtendedMaterial<StandardMaterial, RingMaterialExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct RingMaterialExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: RingDisplayUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation::scene) struct RingLightingUniform {
    /// Inner radius in host radii, outer radius in host radii, normal optical depth, ringshine gain.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Linear RGB material color.
    pub(in crate::presentation::scene) color: Vec4,
    /// Ring plane normal in system coordinates.
    pub(in crate::presentation::scene) plane_normal: Vec4,
    /// Host center in physical display units and physical host radius in display units.
    pub(in crate::presentation::scene) host_position_radius: Vec4,
    /// Low/high profile seed words, profile version and padding.
    pub(in crate::presentation::scene) seed: UVec4,
    pub(in crate::presentation::scene) gaps: [Vec4; 4],
    /// Star offsets from the host, in host radii; W stores apparent angular radius.
    pub(in crate::presentation::scene) star_offsets: [Vec4; MAX_STARS as usize],
    /// Normalized irradiance weights for up to MAX_STARS sources.
    pub(in crate::presentation::scene) star_weights: Vec4,
}

#[derive(ShaderType, Reflect, Debug, Clone)]
pub(in crate::presentation::scene) struct RingDisplayUniform {
    pub(in crate::presentation::scene) position_transform: Vec4,
    /// Inner radius fraction, normal optical depth, roughness, clump strength.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Grain scale, facet slope, intermediate LOD weight, reserved.
    pub(in crate::presentation::scene) detail: Vec4,
    pub(in crate::presentation::scene) lod: Vec4,
    /// Linear RGB profile color.
    pub(in crate::presentation::scene) color: Vec4,
    /// Phase-table quality, screen-space differential-motion weight, reference phase, lighting gain.
    pub(in crate::presentation::scene) motion: Vec4,
    /// Low/high seed words and padding.
    pub(in crate::presentation::scene) seed: UVec4,
    pub(in crate::presentation::scene) basis_u: Vec4,
    pub(in crate::presentation::scene) basis_v: Vec4,
    pub(in crate::presentation::scene) basis_n: Vec4,
    /// Camera position relative to the ring center in ring-local display units; W is host display radius.
    pub(in crate::presentation::scene) closeup_camera: Vec4,
    /// Close-particle radius scale, gap occupancy/visibility floors, and ring-wake debug mode (0 off, 1 flow, 2 Jacobian, 3 inverse residual).
    pub(in crate::presentation::scene) closeup_particle: Vec4,
    /// Camera-ranked per-moon descriptors for this frame's close-particle shader pass.
    pub(in crate::presentation::scene) moon_wakes:
        [RingMoonWakeUniform; RING_MOON_WAKE_SHADER_SLOTS],
    /// Number of leading descriptors selected for this frame.
    pub(in crate::presentation::scene) moon_wake_count: UVec4,
    /// Two bounded crossing patches for each selected wake descriptor.
    pub(in crate::presentation::scene) moon_wake_patches:
        [RingMoonWakePatchUniform; RING_MOON_WAKE_PATCH_SLOTS],
    /// Number of leading crossing patch descriptors packed this frame.
    pub(in crate::presentation::scene) moon_wake_patch_count: UVec4,
    pub(in crate::presentation::scene) gaps: [Vec4; 4],
    pub(in crate::presentation::scene) phase_offsets: [Vec4; RING_PHASE_PACK_COUNT],
    pub(in crate::presentation::scene) lighting: RingLightingUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation::scene) struct RingMoonWakeUniform {
    /// Ring-local moon center in display units; W is the close-detail wake weight.
    pub(in crate::presentation::scene) center_weight: Vec4,
    /// Equatorial/polar proxy axes, along-track recovery length and full wake support radius in display units.
    pub(in crate::presentation::scene) shape_reach: Vec4,
    /// Relative ring-local velocity in meters per second; W repeats its magnitude.
    pub(in crate::presentation::scene) relative_velocity: Vec4,
    /// Leading, trailing, cross-track and vertical half-extents of the asymmetric wake head.
    pub(in crate::presentation::scene) clearance_geometry: Vec4,
    /// Head taper, trailing fullness, radial expansion gain and longitudinal expansion gain.
    pub(in crate::presentation::scene) clearance_profile: Vec4,
    /// Motion direction in XY and ring-plane projection of the moon spin axis in ZW.
    pub(in crate::presentation::scene) motion_axis: Vec4,
    /// Ring-local radial X/Y and prograde along-track X/Y axes.
    pub(in crate::presentation::scene) wing_basis: Vec4,
    /// Radial start/end, half-width and along-track length of the two sheared wings.
    pub(in crate::presentation::scene) wing_geometry: Vec4,
    /// Kepler response orbits, recovery start and cross-track support widths.
    pub(in crate::presentation::scene) wing_flow: Vec4,
    /// Wing root/growth profile followed by site-flow strength and wake-scale displacement cap.
    pub(in crate::presentation::scene) response_profile: Vec4,
    /// Head-shoulder site gain/width, maximum relative site density and core-addition recovery start.
    pub(in crate::presentation::scene) site_profile: Vec4,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation) struct RingMoonWakePatchUniform {
    /// Center in ring-local display units, active weight, and ascending/descending sign.
    pub(in crate::presentation) center_activity: Vec4,
    /// In-plane tail and cross-track axes.
    pub(in crate::presentation) basis: Vec4,
    /// Approach length, downstream length, half-width and maximum height in display units.
    pub(in crate::presentation) extent_height: Vec4,
    /// Wave cycles, phase, approach fraction and downstream decay exponent.
    pub(in crate::presentation) profile: Vec4,
}

impl Default for RingDisplayUniform {
    fn default() -> Self {
        Self {
            position_transform: Vec4::ZERO,
            profile: Vec4::ZERO,
            detail: Vec4::ZERO,
            lod: Vec4::ZERO,
            color: Vec4::ZERO,
            motion: Vec4::ZERO,
            seed: UVec4::ZERO,
            basis_u: Vec4::ZERO,
            basis_v: Vec4::ZERO,
            basis_n: Vec4::ZERO,
            closeup_camera: Vec4::ZERO,
            closeup_particle: Vec4::ZERO,
            moon_wakes: [RingMoonWakeUniform::default(); RING_MOON_WAKE_SHADER_SLOTS],
            moon_wake_count: UVec4::ZERO,
            moon_wake_patches: [RingMoonWakePatchUniform::default(); RING_MOON_WAKE_PATCH_SLOTS],
            moon_wake_patch_count: UVec4::ZERO,
            gaps: [Vec4::ZERO; 4],
            phase_offsets: [Vec4::ZERO; RING_PHASE_PACK_COUNT],
            lighting: RingLightingUniform::default(),
        }
    }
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
            closeup_camera: Vec4::ZERO,
            closeup_particle: Vec4::new(
                RING_PARTICLE_DIAMETER_SCALE,
                RING_GAP_PARTICLE_OCCUPANCY_FLOOR,
                RING_GAP_PARTICLE_VISIBILITY_FLOOR,
                0.0,
            ),
            moon_wakes: [RingMoonWakeUniform::default(); RING_MOON_WAKE_SHADER_SLOTS],
            moon_wake_count: UVec4::ZERO,
            moon_wake_patches: [RingMoonWakePatchUniform::default(); RING_MOON_WAKE_PATCH_SLOTS],
            moon_wake_patch_count: UVec4::ZERO,
            gaps,
            phase_offsets: [Vec4::ZERO; RING_PHASE_PACK_COUNT],
            lighting: RingLightingUniform::default(),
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
