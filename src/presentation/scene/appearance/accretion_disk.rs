use super::central_object::CentralObjectPresentationInput;
use super::seed::AppearanceRandom;
use crate::universe::{AccretionDiskState, BodyKind, SOLAR_MASS_KG};
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const ACCRETION_DISK_SHADER_PATH: &str = "shaders/accretion_disk.wesl";
const ACCRETION_DISK_PROFILE_SALT: u64 = 0x7d8f_3a61_9c52_b407;
const EDDINGTON_LUMINOSITY_W_PER_SOLAR_MASS: f64 = 1.26e31;
const MIN_OUTER_RADIUS_DISPLAY_UNITS: f32 = 16.0;
const MAX_OUTER_RADIUS_DISPLAY_UNITS: f32 = 5_000.0;

pub(in crate::presentation::scene) type AccretionDiskMaterial =
    ExtendedMaterial<StandardMaterial, AccretionDiskExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct AccretionDiskExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: AccretionDiskUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation::scene) struct AccretionDiskUniform {
    /// Elapsed disk phase, stable phase offset, transition visibility, and reserved control.
    pub(in crate::presentation::scene) timing: Vec4,
    /// Inner radius fraction, thickness fraction, turbulent flow strength and emission gain.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Linear RGB outer and inner false-color tones.
    pub(in crate::presentation::scene) outer_color: Vec4,
    pub(in crate::presentation::scene) inner_color: Vec4,
    /// Low and high seed words.
    pub(in crate::presentation::scene) identity: UVec4,
    /// Camera position in the unit-volume proxy's local coordinates.
    pub(in crate::presentation::scene) camera_local: Vec4,
    /// Black-hole lensing strength, shadow radius and proxy half-height in outer-radius units.
    pub(in crate::presentation::scene) lensing: Vec4,
}

/// Render-only accretion-disk properties. Radius values are dimensionless fractions until mapped
/// to the system-scene display envelope; they are not physical disk radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct AccretionDiskVisualProfile {
    pub(in crate::presentation) seed: u64,
    pub(in crate::presentation) relative_extent: f32,
    pub(in crate::presentation) inner_radius_fraction: f32,
    pub(in crate::presentation) thickness_fraction: f32,
    pub(in crate::presentation) turbulence_strength: f32,
    pub(in crate::presentation) rotation_period_simulation_s: f32,
    pub(in crate::presentation) phase_at_epoch_rad: f32,
    pub(in crate::presentation) emission_gain: f32,
    pub(in crate::presentation) outer_color_srgb: [f32; 3],
    pub(in crate::presentation) inner_color_srgb: [f32; 3],
    pub(in crate::presentation) eddington_fraction: f64,
    pub(in crate::presentation) lensing_strength: f32,
    pub(in crate::presentation) shadow_radius_fraction: f32,
    pub(in crate::presentation) lensing_proxy_half_height_fraction: f32,
}

impl AccretionDiskVisualProfile {
    pub(in crate::presentation) fn from_central_object(
        object: CentralObjectPresentationInput,
    ) -> Option<Self> {
        let disk = object.accretion_disk?;
        if !disk.is_valid() || !object.mass_kg.is_finite() || object.mass_kg <= 0.0 {
            return None;
        }
        Some(Self::from_seed_and_state(
            object.profile_seed,
            object.mass_kg,
            disk,
            object.kind,
        ))
    }

    fn from_seed_and_state(
        profile_seed: u64,
        mass_kg: f64,
        disk: AccretionDiskState,
        kind: BodyKind,
    ) -> Self {
        let seed = super::seed::mix_seed(profile_seed ^ ACCRETION_DISK_PROFILE_SALT);
        let mut random = AppearanceRandom(seed);
        let eddington_fraction = (disk.bolometric_luminosity_w
            / (EDDINGTON_LUMINOSITY_W_PER_SOLAR_MASS * mass_kg / SOLAR_MASS_KG))
            .clamp(1.0e-8, 1.0);
        let heat = ((eddington_fraction.log10() + 4.0) / 3.0).clamp(0.0, 1.0) as f32;
        let inner_color_srgb = [1.0, 0.47 + 0.44 * heat, 0.20 + 0.62 * heat];
        let relative_extent = random.range_f32(0.17, 0.28);
        let inner_radius_fraction = random.range_f32(0.16, 0.25);
        let thickness_fraction = random.range_f32(0.035, 0.075);
        let turbulence_strength = random.range_f32(0.42, 0.78);
        let rotation_period_simulation_s = random.range_f32(75.0, 165.0);
        let phase_at_epoch_rad = random.range_f32(0.0, std::f32::consts::TAU);
        let lensing_strength = if kind == BodyKind::BlackHole {
            random.range_f32(0.85, 1.0)
        } else {
            0.0
        };
        let lensing_proxy_half_height_fraction = if kind == BodyKind::BlackHole {
            0.34
        } else {
            thickness_fraction
        };

        Self {
            seed,
            relative_extent,
            inner_radius_fraction,
            thickness_fraction,
            turbulence_strength,
            rotation_period_simulation_s,
            phase_at_epoch_rad,
            emission_gain: 0.58 + 0.42 * heat,
            outer_color_srgb: [0.82, 0.075, 0.035],
            inner_color_srgb,
            eddington_fraction,
            lensing_strength,
            shadow_radius_fraction: inner_radius_fraction * 0.14 * lensing_strength,
            lensing_proxy_half_height_fraction,
        }
    }

    /// Maps the system-scene extent to display units. Both inputs and output use display units;
    /// the seed selects a dimensionless fraction, with a readable floor and safety cap.
    pub(in crate::presentation) fn outer_radius_display_units(
        self,
        system_pan_radius_display_units: f32,
        source_radius_display_units: f32,
    ) -> f32 {
        (system_pan_radius_display_units.max(0.0) * self.relative_extent)
            .max(source_radius_display_units.max(0.15) * 64.0)
            .max(MIN_OUTER_RADIUS_DISPLAY_UNITS)
            .min(MAX_OUTER_RADIUS_DISPLAY_UNITS)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn inner_radius_display_units(
        self,
        outer_radius_display_units: f32,
    ) -> f32 {
        outer_radius_display_units * self.inner_radius_fraction
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn thickness_display_units(
        self,
        outer_radius_display_units: f32,
    ) -> f32 {
        outer_radius_display_units * self.thickness_fraction
    }

    fn uniform(self, elapsed_seconds: f64, camera_local: Vec3) -> AccretionDiskUniform {
        let period = f64::from(self.rotation_period_simulation_s);
        let phase = (elapsed_seconds.rem_euclid(period) / period * std::f64::consts::TAU
            + f64::from(self.phase_at_epoch_rad)) as f32;
        let outer = srgb_to_linear(self.outer_color_srgb);
        let inner = srgb_to_linear(self.inner_color_srgb);
        AccretionDiskUniform {
            timing: Vec4::new(phase, self.phase_at_epoch_rad, 1.0, 0.0),
            profile: Vec4::new(
                self.inner_radius_fraction,
                self.thickness_fraction,
                self.turbulence_strength,
                self.emission_gain,
            ),
            outer_color: Vec4::new(outer[0], outer[1], outer[2], 1.0),
            inner_color: Vec4::new(inner[0], inner[1], inner[2], 1.0),
            identity: UVec4::new(self.seed as u32, (self.seed >> 32) as u32, 0, 0),
            camera_local: camera_local.extend(0.0),
            lensing: Vec4::new(
                self.lensing_strength,
                self.shadow_radius_fraction,
                self.lensing_proxy_half_height_fraction,
                0.0,
            ),
        }
    }
}

impl MaterialExtension for AccretionDiskExtension {
    fn vertex_shader() -> ShaderRef {
        ACCRETION_DISK_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        ACCRETION_DISK_SHADER_PATH.into()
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

pub(in crate::presentation::scene) fn accretion_disk_material(
    profile: AccretionDiskVisualProfile,
    elapsed_seconds: f64,
    camera_local: Vec3,
) -> AccretionDiskMaterial {
    AccretionDiskMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            // Both sides are needed when the camera moves inside the volume proxy.
            cull_mode: None,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: AccretionDiskExtension {
            params: profile.uniform(elapsed_seconds, camera_local),
        },
    }
}

pub(in crate::presentation::scene) fn update_accretion_disk_material(
    materials: &mut Assets<AccretionDiskMaterial>,
    handle: &Handle<AccretionDiskMaterial>,
    profile: AccretionDiskVisualProfile,
    elapsed_seconds: f64,
    camera_local: Vec3,
) {
    if let Some(mut material) = materials.get_mut(handle) {
        material.extension.params = profile.uniform(elapsed_seconds, camera_local);
    }
}

fn srgb_to_linear(color: [f32; 3]) -> [f32; 3] {
    let color = Color::srgb(color[0], color[1], color[2]).to_linear();
    [color.red, color.green, color.blue]
}
