use super::central_object::CentralObjectPresentationInput;
use super::pulsar::NeutronStarPulsarProfile;
use super::seed::AppearanceRandom;
use super::star::StarPresentationInput;
use super::star::blackbody_color_srgb;
use super::star_spots::{STAR_SPOT_GROUP_COUNT, star_spot_states, sunspot_region_weight};
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const STAR_SURFACE_SHADER_PATH: &str = "shaders/star_surface.wesl";
const STAR_ACTIVE_REGION_COUNT: usize = STAR_SPOT_GROUP_COUNT;
const STAR_ACTIVE_REGION_SEED_SALT: u64 = 0x7f4a_7c15_d1b5_4a32;
const STAR_SURFACE_TEXTURE_RATE_MULTIPLIER: f64 = 1.5625;
const STAR_HULL_MOTION_RATE_RAD_PER_DAY: f64 = 0.55;
const TAU: f64 = std::f64::consts::TAU;

pub(in crate::presentation::scene) type StarSurfaceMaterial =
    ExtendedMaterial<StandardMaterial, StarSurfaceExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct StarSurfaceExtension {
    #[uniform(100)]
    pub(in crate::presentation::scene) params: StarSurfaceUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, PartialEq)]
pub(in crate::presentation::scene) struct StarSurfaceUniform {
    /// Linear temperature-derived photosphere color.
    pub(in crate::presentation::scene) color: Vec4,
    /// Wrapped broad convection, cell and granulation phases, then active-region phase.
    pub(in crate::presentation::scene) animation: Vec4,
    /// Convection relief, integrated hull displacement, hull phase, and one reserved value.
    pub(in crate::presentation::scene) surface: Vec4,
    /// Sphere LOD morph, close and ultra-close detail weights, and photosphere emission fade.
    pub(in crate::presentation::scene) lod: Vec4,
    /// Dimensionless granule scale, surface contrast, spot coverage and temporal rate.
    pub(in crate::presentation::scene) appearance_profile: Vec4,
    /// Stable star seed words.
    pub(in crate::presentation::scene) identity: UVec4,
    /// Unit body-local active-region centers; W stores angular radius in radians.
    pub(in crate::presentation::scene) active_centers: [Vec4; STAR_ACTIVE_REGION_COUNT],
    /// Active-region strength, stable phase, sunspot weight and current wrapped phase.
    pub(in crate::presentation::scene) active_profiles: [Vec4; STAR_ACTIVE_REGION_COUNT],
    /// Render-only spin axis in system coordinates, used to orient stable hotspot structure.
    pub(in crate::presentation::scene) pulsar_spin_axis: Vec4,
    /// Magnetic-pole hotspot centers in unit body-local coordinates and angular radius.
    pub(in crate::presentation::scene) hotspot_centers: [Vec4; 2],
    /// Per-pole core strength, halo strength, elongation and tangent-plane orientation.
    pub(in crate::presentation::scene) hotspot_profiles: [Vec4; 2],
}

impl Default for StarSurfaceUniform {
    fn default() -> Self {
        Self {
            color: Vec4::ONE,
            animation: Vec4::ZERO,
            surface: Vec4::new(0.006, 0.026, 0.0, 0.0),
            lod: Vec4::W,
            appearance_profile: Vec4::ONE,
            identity: UVec4::ZERO,
            active_centers: [Vec4::ZERO; STAR_ACTIVE_REGION_COUNT],
            active_profiles: [Vec4::ZERO; STAR_ACTIVE_REGION_COUNT],
            pulsar_spin_axis: Vec4::ZERO,
            hotspot_centers: [Vec4::ZERO; 2],
            hotspot_profiles: [Vec4::ZERO; 2],
        }
    }
}

impl StarSurfaceUniform {
    pub(in crate::presentation::scene) fn from_input(input: StarPresentationInput) -> Self {
        let temperature_color = Color::srgb(
            input.blackbody_color_srgb[0],
            input.blackbody_color_srgb[1],
            input.blackbody_color_srgb[2],
        )
        .to_linear();
        let mut random = AppearanceRandom(input.appearance_seed ^ STAR_ACTIVE_REGION_SEED_SALT);
        let active_centers = [Vec4::ZERO; STAR_ACTIVE_REGION_COUNT];
        let mut active_profiles = [Vec4::ZERO; STAR_ACTIVE_REGION_COUNT];
        for profile in &mut active_profiles {
            *profile = Vec4::new(0.0, random.range_f32(0.0, std::f32::consts::TAU), 0.0, 0.0);
        }

        let mut uniform = Self {
            color: Vec4::new(
                temperature_color.red,
                temperature_color.green,
                temperature_color.blue,
                1.0,
            ),
            identity: UVec4::new(
                input.appearance_seed as u32,
                (input.appearance_seed >> 32) as u32,
                0,
                0,
            ),
            appearance_profile: Vec4::new(
                input.visual_profile.granulation_scale,
                input.visual_profile.granulation_contrast,
                input.visual_profile.spot_coverage_multiplier,
                input.visual_profile.texture_rate,
            ),
            active_centers,
            active_profiles,
            ..default()
        };
        uniform.update_activity_for_elapsed_days(input, 0.0);
        uniform
    }

    pub(in crate::presentation::scene) fn from_white_dwarf(
        input: CentralObjectPresentationInput,
    ) -> Self {
        let [red, green, blue] =
            blackbody_color_srgb(input.effective_temperature_k.unwrap_or(10_000.0));
        let temperature_color = Color::srgb(red, green, blue).to_linear();
        Self {
            color: Vec4::new(
                temperature_color.red,
                temperature_color.green,
                temperature_color.blue,
                1.0,
            ),
            // The shared shader gets stable texture identity, restrained surface relief,
            // and no active magnetic regions for a white dwarf.
            surface: Vec4::new(0.0012, 0.00015, 0.0, 0.0),
            lod: Vec4::W,
            appearance_profile: Vec4::new(0.72, 0.80, 0.75, 0.08),
            identity: UVec4::new(
                input.profile_seed as u32,
                (input.profile_seed >> 32) as u32,
                0,
                0,
            ),
            active_centers: [Vec4::X; STAR_ACTIVE_REGION_COUNT],
            active_profiles: [Vec4::ZERO; STAR_ACTIVE_REGION_COUNT],
            ..default()
        }
    }

    pub(in crate::presentation::scene) fn from_neutron_star(
        input: CentralObjectPresentationInput,
        pulsar_profile: NeutronStarPulsarProfile,
    ) -> Self {
        let [red, green, blue] = input.display_color_srgb();
        let temperature_color = Color::srgb(red, green, blue).to_linear();
        let mut uniform = Self {
            color: Vec4::new(
                temperature_color.red,
                temperature_color.green,
                temperature_color.blue,
                1.0,
            ),
            // Compact-star surface relief is intentionally much smaller than the shared
            // ordinary-star default so close views keep a round limb.
            surface: Vec4::new(0.0003, 0.00004, 0.0, 0.0),
            // Reuse the ordinary photosphere while adding soft, rotating magnetic-pole caps.
            identity: UVec4::new(
                input.profile_seed as u32,
                (input.profile_seed >> 32) as u32,
                0,
                0,
            ),
            ..default()
        };
        uniform.update_neutron_star_hotspots(pulsar_profile);
        uniform
    }

    pub(in crate::presentation::scene) fn update_neutron_star_hotspots(
        &mut self,
        pulsar_profile: NeutronStarPulsarProfile,
    ) {
        self.pulsar_spin_axis = pulsar_profile
            .spin_axis_system
            .as_vec3()
            .normalize_or_zero()
            .extend(0.0);
        let magnetic_axis = pulsar_profile
            .magnetic_axis_system_at_epoch
            .as_vec3()
            .normalize_or_zero();
        let centers = [magnetic_axis, -magnetic_axis];
        for index in 0..2 {
            let center = centers[index].normalize_or_zero();
            self.hotspot_centers[index] =
                center.extend(pulsar_profile.hotspot_angular_radius_rad as f32);
            self.hotspot_profiles[index] = Vec4::new(
                pulsar_profile.hotspot_strengths[index],
                pulsar_profile.hotspot_halo_strengths[index],
                pulsar_profile.hotspot_shape_elongations[index],
                pulsar_profile.hotspot_shape_orientations_rad[index],
            );
        }
    }

    pub(in crate::presentation::scene) fn update_activity_for_elapsed_days(
        &mut self,
        input: StarPresentationInput,
        elapsed_days: f64,
    ) {
        for (index, activity) in star_spot_states(input, elapsed_days)
            .into_iter()
            .enumerate()
        {
            self.active_centers[index] =
                activity.center_direction.extend(activity.region_radius_rad);
            self.active_profiles[index].x = activity.activity_strength;
            self.active_profiles[index].z = sunspot_region_weight(activity);
        }
    }

    pub(in crate::presentation::scene) fn animation_for_elapsed_days(
        &self,
        elapsed_days: f64,
        texture_rate: f32,
    ) -> Vec4 {
        let phase = |rate: f64| {
            let angle = (elapsed_days * rate * f64::from(texture_rate)).rem_euclid(TAU);
            if angle.is_finite() { angle as f32 } else { 0.0 }
        };
        Vec4::new(
            phase(0.55 * STAR_SURFACE_TEXTURE_RATE_MULTIPLIER),
            phase(3.2 * STAR_SURFACE_TEXTURE_RATE_MULTIPLIER),
            phase(18.0 * STAR_SURFACE_TEXTURE_RATE_MULTIPLIER),
            phase(0.06),
        )
    }

    pub(in crate::presentation::scene) fn hull_phase_for_elapsed_days(
        elapsed_days: f64,
        texture_rate: f32,
    ) -> f32 {
        let angle = (elapsed_days * STAR_HULL_MOTION_RATE_RAD_PER_DAY * f64::from(texture_rate))
            .rem_euclid(TAU);
        if angle.is_finite() { angle as f32 } else { 0.0 }
    }

    pub(in crate::presentation::scene) fn update_active_region_phases(
        &mut self,
        elapsed_days: f64,
    ) {
        for profile in &mut self.active_profiles {
            let phase_rate = 0.012 + f64::from((profile.y * 0.618_034).fract()) * 0.028;
            let angle = (elapsed_days.mul_add(phase_rate, f64::from(profile.y))).rem_euclid(TAU);
            profile.w = if angle.is_finite() {
                angle as f32
            } else {
                profile.y
            };
        }
    }
}

impl MaterialExtension for StarSurfaceExtension {
    fn vertex_shader() -> ShaderRef {
        STAR_SURFACE_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        STAR_SURFACE_SHADER_PATH.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        STAR_SURFACE_SHADER_PATH.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        STAR_SURFACE_SHADER_PATH.into()
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub(in crate::presentation::scene) fn star_surface_material(
    input: StarPresentationInput,
) -> StarSurfaceMaterial {
    make_star_surface_material(StarSurfaceUniform::from_input(input))
}

pub(in crate::presentation::scene) fn white_dwarf_star_surface_material(
    input: CentralObjectPresentationInput,
) -> StarSurfaceMaterial {
    make_star_surface_material(StarSurfaceUniform::from_white_dwarf(input))
}

pub(in crate::presentation::scene) fn neutron_star_surface_material(
    input: CentralObjectPresentationInput,
    pulsar_profile: NeutronStarPulsarProfile,
) -> StarSurfaceMaterial {
    make_star_surface_material(StarSurfaceUniform::from_neutron_star(input, pulsar_profile))
}

fn make_star_surface_material(params: StarSurfaceUniform) -> StarSurfaceMaterial {
    StarSurfaceMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: StarSurfaceExtension { params },
    }
}
