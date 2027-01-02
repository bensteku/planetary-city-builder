use super::seed::surface_seed;
use super::star_activity::StarActivityComplex;
use super::star_profile::StarVisualProfile;
use crate::universe::{
    BodyKind, BodyRecord, SOLAR_LUMINOSITY_W, StellarClassification,
    approximate_stellar_classification, effective_temperature_k,
};
use bevy::prelude::Color;

const STAR_PRESENTATION_VERSION: u32 = 1;
const STAR_PRESENTATION_SEED_DOMAIN_ID: u32 = 1;
const MIN_PLANCKIAN_TEMPERATURE_K: f64 = 1_667.0;
const MAX_PLANCKIAN_TEMPERATURE_K: f64 = 25_000.0;

/// Renderer-facing star inputs derived from physical star data and stable identity.
///
/// The physical record remains authoritative. This value is rebuilt from it so edits to
/// radius or luminosity cannot leave a cached temperature or light color behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StarPresentationInput {
    pub(in crate::presentation) appearance_version: u32,
    pub(in crate::presentation) appearance_seed: u64,
    pub(in crate::presentation) mass_kg: f64,
    pub(in crate::presentation) radius_m: f64,
    pub(in crate::presentation) luminosity_w: f64,
    pub(in crate::presentation) effective_temperature_k: f64,
    pub(in crate::presentation) derived_mk_class: Option<StellarClassification>,
    pub(in crate::presentation) color_mapping_temperature_k: f64,
    pub(in crate::presentation) blackbody_color_srgb: [f32; 3],
    pub(in crate::presentation) visual_profile: StarVisualProfile,
    pub(in crate::presentation) activity: StarActivityComplex,
}

pub(in crate::presentation) fn star_presentation_input(
    system_seed: u64,
    body: &BodyRecord,
) -> Option<StarPresentationInput> {
    if body.kind != BodyKind::Star
        || !body.mass_kg.is_finite()
        || body.mass_kg <= 0.0
        || !body.radius_m.is_finite()
        || body.radius_m <= 0.0
    {
        return None;
    }

    let luminosity_w = body.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W);
    if !luminosity_w.is_finite() || luminosity_w <= 0.0 {
        return None;
    }

    let effective_temperature_k = effective_temperature_k(luminosity_w, body.radius_m)?;
    let color_mapping_temperature_k =
        effective_temperature_k.clamp(MIN_PLANCKIAN_TEMPERATURE_K, MAX_PLANCKIAN_TEMPERATURE_K);
    let derived_mk_class =
        approximate_stellar_classification(body.mass_kg, body.radius_m, luminosity_w);
    let appearance_seed = surface_seed(system_seed, body.id, STAR_PRESENTATION_SEED_DOMAIN_ID);
    let visual_profile = StarVisualProfile::from_star(
        appearance_seed,
        body.mass_kg,
        body.radius_m,
        effective_temperature_k,
        body.spin.angular_speed_rad_s,
    );
    Some(StarPresentationInput {
        appearance_version: STAR_PRESENTATION_VERSION,
        appearance_seed,
        mass_kg: body.mass_kg,
        radius_m: body.radius_m,
        luminosity_w,
        effective_temperature_k,
        derived_mk_class,
        color_mapping_temperature_k,
        blackbody_color_srgb: blackbody_color_srgb(color_mapping_temperature_k),
        activity: StarActivityComplex::from_seed(appearance_seed, visual_profile),
        visual_profile,
    })
}

impl StarPresentationInput {
    pub(in crate::presentation) fn scene_light_color(self) -> Color {
        let [red, green, blue] = self.blackbody_color_srgb;
        Color::srgb(red, green, blue)
    }
}

pub(in crate::presentation::scene) fn blackbody_color_srgb(temperature_k: f64) -> [f32; 3] {
    let temperature_k =
        temperature_k.clamp(MIN_PLANCKIAN_TEMPERATURE_K, MAX_PLANCKIAN_TEMPERATURE_K);
    // Kim et al. (2002) piecewise approximation to the CIE 1931 Planckian locus.
    // Its supported range is 1667–25000 K; extreme values clamp to that range.
    let x = if temperature_k < 4_000.0 {
        -0.266_123_9e9 / temperature_k.powi(3) - 0.234_358_9e6 / temperature_k.powi(2)
            + 0.877_695_6e3 / temperature_k
            + 0.179_910
    } else {
        -3.025_846_9e9 / temperature_k.powi(3)
            + 2.107_037_9e6 / temperature_k.powi(2)
            + 0.222_634_7e3 / temperature_k
            + 0.240_390
    };
    let y = if temperature_k < 2_222.0 {
        -1.106_381_4 * x.powi(3) - 1.348_110_20 * x.powi(2) + 2.185_558_32 * x - 0.202_196_83
    } else if temperature_k < 4_000.0 {
        -0.954_947_6 * x.powi(3) - 1.374_185_93 * x.powi(2) + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x.powi(3) - 5.873_386_70 * x.powi(2) + 3.751_129_97 * x - 0.370_014_83
    };

    let xyz = [x / y, 1.0, (1.0 - x - y) / y];
    let linear_rgb = [
        3.240_454_2 * xyz[0] - 1.537_138_5 * xyz[1] - 0.498_531_4 * xyz[2],
        -0.969_266_0 * xyz[0] + 1.876_010_8 * xyz[1] + 0.041_556_0 * xyz[2],
        0.055_643_4 * xyz[0] - 0.204_025_9 * xyz[1] + 1.057_225_2 * xyz[2],
    ];
    let linear_rgb = linear_rgb.map(|channel| channel.max(0.0));
    let maximum = linear_rgb.into_iter().fold(0.0_f64, f64::max);
    if !maximum.is_finite() || maximum <= 0.0 {
        return [1.0, 1.0, 1.0];
    }

    linear_rgb.map(|channel| {
        let channel = channel / maximum;
        let srgb = if channel <= 0.003_130_8 {
            12.92 * channel
        } else {
            1.055 * channel.powf(1.0 / 2.4) - 0.055
        };
        srgb.clamp(0.0, 1.0) as f32
    })
}
