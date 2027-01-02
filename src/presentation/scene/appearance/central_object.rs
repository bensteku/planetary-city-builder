use super::seed::surface_seed;
use super::star::blackbody_color_srgb;
use crate::universe::{
    AccretionDiskState, BodyKind, BodyRecord, SOLAR_LUMINOSITY_W, effective_temperature_k,
};
use bevy::prelude::Color;

mod marker_inputs;
pub(in crate::presentation) use marker_inputs::{
    SystemCenterMarkerComponent, SystemCenterMarkerComposition, central_object_marker_inputs,
    compose_system_center_marker,
};

pub(in crate::presentation) const CENTRAL_OBJECT_PRESENTATION_VERSION: u32 = 1;
const CENTRAL_OBJECT_PRESENTATION_SEED_DOMAIN_ID: u32 = 1;

const NEUTRON_STAR_COLOR_MIN_TEMPERATURE_K: f64 = 100_000.0;
const NEUTRON_STAR_COLOR_MAX_TEMPERATURE_K: f64 = 2_000_000.0;
const NEUTRON_STAR_BLUE_WHITE_SRGB: [f32; 3] = [0.72, 0.84, 1.0];
pub(in crate::presentation) const NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K: f64 = 300_000.0;
pub(in crate::presentation) const NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K: f64 = 500_000.0;
// Render-only floor anchors expressed as dimensionless multiples of SOLAR_LUMINOSITY_W.
pub(in crate::presentation) const NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES: f64 = 0.5;
pub(in crate::presentation) const NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES: f64 = 1.0;

/// Renderer-facing contract for every system-center object, derived from its authoritative record.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct CentralObjectPresentationInput {
    pub(in crate::presentation) kind: BodyKind,
    pub(in crate::presentation) profile_version: u32,
    pub(in crate::presentation) profile_seed: u64,
    pub(in crate::presentation) mass_kg: f64,
    pub(in crate::presentation) physical_radius_m: f64,
    pub(in crate::presentation) intrinsic_luminosity_w: Option<f64>,
    pub(in crate::presentation) effective_temperature_k: Option<f64>,
    pub(in crate::presentation) emitted_luminosity_w: Option<f64>,
    pub(in crate::presentation) presentation_illumination_luminosity_w: Option<f64>,
    pub(in crate::presentation) accretion_disk: Option<AccretionDiskState>,
}

impl CentralObjectPresentationInput {
    pub(in crate::presentation) fn display_color_srgb(self) -> [f32; 3] {
        match self.kind {
            BodyKind::NeutronStar => neutron_star_display_color_srgb(
                self.effective_temperature_k
                    .unwrap_or(NEUTRON_STAR_COLOR_MIN_TEMPERATURE_K),
            ),
            _ => self
                .effective_temperature_k
                .map_or([1.0; 3], blackbody_color_srgb),
        }
    }

    pub(in crate::presentation::scene) fn scene_light_color(self) -> Color {
        let [red, green, blue] = self.display_color_srgb();
        Color::srgb(red, green, blue)
    }
}

/// Renderer-facing emitted power in watts. Neutron stars receive a temperature-conditioned
/// minimum for visual illumination; authoritative physical luminosity is left unchanged.
pub(in crate::presentation::scene) fn presentation_illumination_luminosity_w(
    body: &BodyRecord,
) -> Option<f64> {
    let emitted_luminosity_w = body.emitted_luminosity_w()?;
    if body.kind != BodyKind::NeutronStar {
        return Some(emitted_luminosity_w);
    }
    let intrinsic_luminosity_w = body.luminosity_w?;
    let temperature_k = effective_temperature_k(intrinsic_luminosity_w, body.radius_m)?;
    let surface_luminosity_w =
        intrinsic_luminosity_w.max(neutron_star_illumination_floor_luminosity_w(temperature_k));
    let disk_luminosity_w = body
        .accretion_disk
        .map_or(0.0, |disk| disk.bolometric_luminosity_w);
    let total_luminosity_w = surface_luminosity_w + disk_luminosity_w;
    total_luminosity_w.is_finite().then_some(total_luminosity_w)
}

fn neutron_star_illumination_floor_luminosity_w(temperature_k: f64) -> f64 {
    let temperature_k = temperature_k.clamp(
        NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K,
        NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K,
    );
    let temperature_fraction = ((temperature_k.ln()
        - NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K.ln())
        / (NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K.ln()
            - NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K.ln()))
    .clamp(0.0, 1.0);
    let solar_luminosities = NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES
        + (NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES
            - NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES)
            * temperature_fraction;
    solar_luminosities * SOLAR_LUMINOSITY_W
}

fn neutron_star_display_color_srgb(temperature_k: f64) -> [f32; 3] {
    let temperature_k = temperature_k.clamp(
        NEUTRON_STAR_COLOR_MIN_TEMPERATURE_K,
        NEUTRON_STAR_COLOR_MAX_TEMPERATURE_K,
    );
    let blue_fraction = ((temperature_k.ln() - NEUTRON_STAR_COLOR_MIN_TEMPERATURE_K.ln())
        / (NEUTRON_STAR_COLOR_MAX_TEMPERATURE_K.ln() - NEUTRON_STAR_COLOR_MIN_TEMPERATURE_K.ln()))
        as f32;
    [
        1.0 + (NEUTRON_STAR_BLUE_WHITE_SRGB[0] - 1.0) * blue_fraction,
        1.0 + (NEUTRON_STAR_BLUE_WHITE_SRGB[1] - 1.0) * blue_fraction,
        1.0,
    ]
}

pub(in crate::presentation) fn central_object_presentation_input(
    system_seed: u64,
    body: &BodyRecord,
) -> Option<CentralObjectPresentationInput> {
    if !body.kind.is_system_center()
        || !body.mass_kg.is_finite()
        || body.mass_kg <= 0.0
        || !body.radius_m.is_finite()
        || body.radius_m <= 0.0
    {
        return None;
    }

    let intrinsic_luminosity_w = if body.kind.has_intrinsic_luminosity() {
        let luminosity = body.luminosity_w?;
        if !luminosity.is_finite() || luminosity <= 0.0 {
            return None;
        }
        Some(luminosity)
    } else {
        None
    };
    let supports_accretion_disk = matches!(body.kind, BodyKind::NeutronStar | BodyKind::BlackHole);
    let accretion_disk = if supports_accretion_disk {
        if body.accretion_disk.is_some_and(|disk| !disk.is_valid()) {
            return None;
        }
        body.accretion_disk
    } else {
        if body.accretion_disk.is_some() {
            return None;
        }
        None
    };
    let effective_temperature_k = intrinsic_luminosity_w
        .and_then(|luminosity| effective_temperature_k(luminosity, body.radius_m));
    if body.kind.has_intrinsic_luminosity() && effective_temperature_k.is_none() {
        return None;
    }

    Some(CentralObjectPresentationInput {
        kind: body.kind,
        profile_version: CENTRAL_OBJECT_PRESENTATION_VERSION,
        profile_seed: surface_seed(
            system_seed,
            body.id,
            CENTRAL_OBJECT_PRESENTATION_SEED_DOMAIN_ID,
        ),
        mass_kg: body.mass_kg,
        physical_radius_m: body.radius_m,
        intrinsic_luminosity_w,
        effective_temperature_k,
        emitted_luminosity_w: body.emitted_luminosity_w(),
        presentation_illumination_luminosity_w: presentation_illumination_luminosity_w(body),
        accretion_disk,
    })
}
