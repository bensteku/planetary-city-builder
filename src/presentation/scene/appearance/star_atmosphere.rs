use super::super::geometry::{STAR_JET_COUNT, STAR_STREAMER_FAN_COUNT};
use super::star::StarPresentationInput;
use super::star_corona::{STAR_CORONAL_HOLE_CAPACITY, StarCoronaState, star_corona_state};
use super::star_jets::star_jet_states;
use super::star_spots::{STAR_SPOT_GROUP_COUNT, star_spot_states};
use bevy::material::OpaqueRendererMethod;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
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
    /// Seeded smooth short, medium and long term motion plus site progress.
    pub(in crate::presentation::scene) animation: Vec4,
    /// Smooth long-term corona drift independent from active-region schedules.
    pub(in crate::presentation::scene) corona_motion: Vec4,
    /// Layer marker (chromosphere, hot strands, cool filaments or streamers), opacity, motion and visibility.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Stable star seed words.
    pub(in crate::presentation::scene) identity: UVec4,
    /// Center and angular scale of the shared active surface region.
    pub(in crate::presentation::scene) complex: Vec4,
    /// Orientation, footpoint separation and activity strength.
    pub(in crate::presentation::scene) complex_profile: Vec4,
    /// Seeded active-region centers used to distribute atmospheric strands over the globe.
    pub(in crate::presentation::scene) site_centers: [Vec4; STAR_SPOT_GROUP_COUNT],
    /// Site orientation, footpoint spacing, activity and lifecycle progress.
    pub(in crate::presentation::scene) site_profiles: [Vec4; STAR_SPOT_GROUP_COUNT],
    /// Outburst strength, lifecycle progress and two reserved controls.
    pub(in crate::presentation::scene) eruption: Vec4,
    /// Three deterministic jet event states: strength, progress, length and orientation.
    pub(in crate::presentation::scene) jets: [Vec4; STAR_JET_COUNT],
    /// Independent low-density coronal-hole centers and angular radii.
    pub(in crate::presentation::scene) coronal_holes: [Vec4; STAR_CORONAL_HOLE_CAPACITY],
    /// Coronal-hole strength, lifecycle progress and duration.
    pub(in crate::presentation::scene) coronal_hole_profiles: [Vec4; STAR_CORONAL_HOLE_CAPACITY],
    /// Independent streamer roots and angular root widths.
    pub(in crate::presentation::scene) streamers: [Vec4; STAR_STREAMER_FAN_COUNT],
    /// Streamer orientation, radial length, spread and activity strength.
    pub(in crate::presentation::scene) streamer_profiles: [Vec4; STAR_STREAMER_FAN_COUNT],
}

impl Default for StarAtmosphereUniform {
    fn default() -> Self {
        Self {
            color: Vec4::ONE,
            animation: Vec4::ZERO,
            corona_motion: Vec4::ZERO,
            profile: Vec4::ZERO,
            identity: UVec4::ZERO,
            complex: Vec4::ZERO,
            complex_profile: Vec4::ZERO,
            site_centers: [Vec4::ZERO; STAR_SPOT_GROUP_COUNT],
            site_profiles: [Vec4::ZERO; STAR_SPOT_GROUP_COUNT],
            eruption: Vec4::ZERO,
            jets: [Vec4::ZERO; STAR_JET_COUNT],
            coronal_holes: [Vec4::ZERO; STAR_CORONAL_HOLE_CAPACITY],
            coronal_hole_profiles: [Vec4::ZERO; STAR_CORONAL_HOLE_CAPACITY],
            streamers: [Vec4::ZERO; STAR_STREAMER_FAN_COUNT],
            streamer_profiles: [Vec4::ZERO; STAR_STREAMER_FAN_COUNT],
        }
    }
}

impl StarAtmosphereUniform {
    fn from_input(input: StarPresentationInput, layer: f32) -> Self {
        Self::at_elapsed_days(input, 0.0, 1.0, layer)
    }

    fn at_elapsed_days(
        input: StarPresentationInput,
        elapsed_days: f64,
        visibility: f32,
        layer: f32,
    ) -> Self {
        let source = Color::srgb(
            input.blackbody_color_srgb[0],
            input.blackbody_color_srgb[1],
            input.blackbody_color_srgb[2],
        )
        .to_linear();
        let source_rgb = Vec3::new(source.red, source.green, source.blue);
        let display_color = source_rgb.lerp(Vec3::ONE, 0.2);
        let is_chromosphere = layer < 0.5;
        let is_filament = layer > 1.5 && layer < 2.5;
        let is_streamer_layer = layer > 2.5;
        let opacity = if is_chromosphere {
            0.94
        } else if is_filament {
            0.86
        } else if is_streamer_layer {
            0.55
        } else {
            0.72
        } * (0.50 + 0.50 * input.visual_profile.magnetic_activity).clamp(0.42, 1.24);
        let vertex_motion = if is_chromosphere {
            0.012
        } else if is_streamer_layer {
            0.018
        } else {
            0.035
        } * input.visual_profile.texture_rate;
        let activity = input.activity.state_at_days(elapsed_days);
        let site_states = star_spot_states(input, elapsed_days);
        let site_centers =
            site_states.map(|site| site.center_direction.extend(site.region_radius_rad));
        let site_profiles = std::array::from_fn(|index| {
            let site = site_states[index];
            Vec4::new(
                site.orientation_rad,
                site.footpoint_separation_rad,
                site.activity_strength,
                site.site_progress,
            )
        });
        let jet_states = star_jet_states(
            input.appearance_seed,
            elapsed_days * 86_400.0,
            input.visual_profile,
        );
        let jets = std::array::from_fn(|jet_index| {
            let site_index = jet_index * 3;
            let jet = jet_states[jet_index];
            Vec4::new(
                jet.strength * site_states[site_index].activity_strength,
                jet.progress,
                jet.length_scale,
                jet.orientation_rad,
            )
        });
        let corona: StarCoronaState =
            star_corona_state(input.appearance_seed, elapsed_days, input.visual_profile);
        let coronal_holes = corona
            .holes
            .map(|hole| hole.center_direction.extend(hole.angular_radius_rad));
        let coronal_hole_profiles = corona.holes.map(|hole| {
            Vec4::new(
                hole.strength,
                hole.progress,
                hole.duration_days,
                hole.event_index as f32,
            )
        });
        let streamers = corona
            .streamer_fans
            .map(|fan| fan.root_direction.extend(fan.root_width_rad));
        let streamer_profiles = corona.streamer_fans.map(|fan| {
            Vec4::new(
                fan.orientation_rad,
                fan.length_radii,
                fan.spread_radii,
                fan.strength,
            )
        });
        Self {
            color: display_color.extend(1.0),
            corona_motion: corona.motion,
            profile: Vec4::new(layer, opacity, vertex_motion, visibility),
            identity: UVec4::new(
                input.appearance_seed as u32,
                (input.appearance_seed >> 32) as u32,
                activity.morphology_seed,
                0,
            ),
            complex: activity.center_direction.extend(activity.region_radius_rad),
            complex_profile: Vec4::new(
                activity.orientation_rad,
                activity.footpoint_separation_rad,
                activity.activity_strength,
                0.0,
            ),
            site_centers,
            site_profiles,
            animation: Vec4::new(
                activity.temporal_motion.x,
                activity.temporal_motion.y,
                activity.temporal_motion.z,
                activity.site_progress,
            ),
            eruption: Vec4::new(
                activity.eruption_strength,
                activity.eruption_progress,
                activity.site_progress,
                0.0,
            ),
            jets,
            coronal_holes,
            coronal_hole_profiles,
            streamers,
            streamer_profiles,
            ..default()
        }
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
        // The base material selects additive plasma or blended filaments.
        None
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
    star_atmosphere_material_for_layer(input, 1.0)
}

pub(in crate::presentation::scene) fn star_chromosphere_material(
    input: StarPresentationInput,
) -> StarAtmosphereMaterial {
    star_atmosphere_material_for_layer(input, 0.0)
}

pub(in crate::presentation::scene) fn star_filament_material(
    input: StarPresentationInput,
) -> StarAtmosphereMaterial {
    star_atmosphere_material_for_layer(input, 2.0)
}

pub(in crate::presentation::scene) fn star_large_scale_corona_material(
    input: StarPresentationInput,
) -> StarAtmosphereMaterial {
    star_atmosphere_material_for_layer(input, 3.0)
}

fn star_atmosphere_material_for_layer(
    input: StarPresentationInput,
    layer: f32,
) -> StarAtmosphereMaterial {
    let alpha_mode = if layer > 1.5 && layer < 2.5 {
        AlphaMode::Blend
    } else {
        AlphaMode::Add
    };
    StarAtmosphereMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode,
            cull_mode: None,
            unlit: true,
            opaque_render_method: OpaqueRendererMethod::Forward,
            ..default()
        },
        extension: StarAtmosphereExtension {
            params: StarAtmosphereUniform::from_input(input, layer),
        },
    }
}

pub(in crate::presentation::scene) fn update_star_atmosphere_material(
    materials: &mut Assets<StarAtmosphereMaterial>,
    handle: &Handle<StarAtmosphereMaterial>,
    input: StarPresentationInput,
    elapsed_days: f64,
    projected_diameter_px: f32,
) {
    let Some(mut material) = materials.get_mut(handle) else {
        return;
    };
    let params = &mut material.extension.params;
    let visibility = smoothstep01((projected_diameter_px - 48.0) / (180.0 - 48.0));
    let desired =
        StarAtmosphereUniform::at_elapsed_days(input, elapsed_days, visibility, params.profile.x);
    if params.identity != desired.identity
        || params.color != desired.color
        || params.profile != desired.profile
        || params.complex != desired.complex
        || params.complex_profile != desired.complex_profile
        || params.site_centers != desired.site_centers
        || params.site_profiles != desired.site_profiles
        || params.jets != desired.jets
        || params.coronal_holes != desired.coronal_holes
        || params.coronal_hole_profiles != desired.coronal_hole_profiles
        || params.streamers != desired.streamers
        || params.streamer_profiles != desired.streamer_profiles
    {
        *params = desired;
    }
    params.animation = desired.animation;
    params.corona_motion = desired.corona_motion;
    params.eruption = desired.eruption;
}

fn smoothstep01(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
