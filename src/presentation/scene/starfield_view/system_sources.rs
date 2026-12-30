use super::config::StarfieldViewConfig;
use crate::{
    presentation::scene::appearance::central_object_marker_inputs,
    starfield::StarfieldPositionM,
    universe::{GlobalSystemRecord, GlobalUniverse, SOLAR_LUMINOSITY_W, SystemId},
};
use bevy::prelude::{Color, Vec3};

const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;
const SOLAR_ABSOLUTE_MAGNITUDE_G: f64 = 4.67;
/// Faint display-only luminosity for an otherwise dark system, in solar luminosities.
const SYSTEM_POINT_FLOOR_SOLAR_LUMINOSITIES: f64 = 1.0e-4;

#[derive(Clone, Copy)]
pub(super) struct SystemStarfieldSource {
    pub(super) system_id: SystemId,
    pub(super) position_m: StarfieldPositionM,
    luminosity_w: f64,
    linear_color: Vec3,
}

#[derive(Default)]
pub(in crate::presentation::scene) struct SystemStarfieldSourceCatalog {
    sources: Vec<SystemStarfieldSource>,
    initialized: bool,
}

impl SystemStarfieldSourceCatalog {
    pub(super) fn synchronize(&mut self, universe: &GlobalUniverse) {
        self.sources.clear();
        self.sources.reserve(universe.system_count());
        self.sources
            .extend(universe.systems().filter_map(system_starfield_source));
        self.initialized = true;
    }

    pub(super) const fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub(super) fn sources(&self) -> &[SystemStarfieldSource] {
        &self.sources
    }
}

fn system_starfield_source(record: &GlobalSystemRecord) -> Option<SystemStarfieldSource> {
    let mut total_luminosity_w = 0.0;
    let mut weighted_linear_color = [0.0; 3];
    let mut fallback_linear_color = None;

    for (_, central_object) in central_object_marker_inputs(record) {
        let [red_srgb, green_srgb, blue_srgb] = central_object.display_color_srgb();
        let color = Color::srgb(red_srgb, green_srgb, blue_srgb).to_linear();
        let linear_color = Vec3::new(color.red, color.green, color.blue);
        fallback_linear_color.get_or_insert(linear_color);
        let Some(luminosity_w) = central_object
            .presentation_illumination_luminosity_w
            .filter(|value| value.is_finite() && *value > 0.0)
        else {
            continue;
        };
        total_luminosity_w += luminosity_w;
        weighted_linear_color[0] += f64::from(color.red) * luminosity_w;
        weighted_linear_color[1] += f64::from(color.green) * luminosity_w;
        weighted_linear_color[2] += f64::from(color.blue) * luminosity_w;
    }

    let Some(fallback_linear_color) = fallback_linear_color else {
        return None;
    };
    if !total_luminosity_w.is_finite() || total_luminosity_w < 0.0 {
        return None;
    }
    let luminosity_w =
        total_luminosity_w.max(SYSTEM_POINT_FLOOR_SOLAR_LUMINOSITIES * SOLAR_LUMINOSITY_W);
    let linear_color = if total_luminosity_w > 0.0 {
        Vec3::new(
            (weighted_linear_color[0] / total_luminosity_w) as f32,
            (weighted_linear_color[1] / total_luminosity_w) as f32,
            (weighted_linear_color[2] / total_luminosity_w) as f32,
        )
    } else {
        fallback_linear_color
    };
    if !linear_color.is_finite() || linear_color.max_element() <= 0.0 {
        return None;
    }

    Some(SystemStarfieldSource {
        system_id: record.id(),
        position_m: record.localization().position_m(),
        luminosity_w,
        linear_color,
    })
}

pub(super) fn system_starfield_intensity(
    source: SystemStarfieldSource,
    distance_m: f64,
    starfield_view: &StarfieldViewConfig,
) -> Option<f32> {
    if !distance_m.is_finite() || distance_m <= 0.0 {
        return None;
    }
    let distance_pc = distance_m / METERS_PER_PARSEC;
    let luminosity_solar = source.luminosity_w / SOLAR_LUMINOSITY_W;
    if !distance_pc.is_finite()
        || distance_pc <= 0.0
        || !luminosity_solar.is_finite()
        || luminosity_solar <= 0.0
    {
        return None;
    }

    // Treat aggregate bolometric luminosity as Gaia-G luminosity for this point-source LOD.
    let apparent_magnitude_g = SOLAR_ABSOLUTE_MAGNITUDE_G - 2.5 * luminosity_solar.log10()
        + 5.0 * (distance_pc / 10.0).log10();
    let mapping = starfield_view.presentation_settings().point_mapping();
    let intensity = (f64::from(mapping.intensity_at_reference)
        * 10.0_f64.powf(-0.4 * (apparent_magnitude_g - mapping.reference_magnitude_g)))
    .min(f64::from(mapping.maximum_intensity)) as f32;
    (intensity.is_finite() && intensity > 0.0).then_some(intensity)
}

pub(super) fn system_starfield_color(source: SystemStarfieldSource) -> Vec3 {
    source.linear_color
}
