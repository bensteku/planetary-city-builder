use super::seed::surface_seed;
use super::star::blackbody_color_srgb;
use crate::universe::{
    BlackHoleAccretionDisk, BodyKind, BodyRecord, effective_temperature_k,
};
use bevy::prelude::Color;

pub(in crate::presentation) const CENTRAL_OBJECT_PRESENTATION_VERSION: u32 = 1;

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
    pub(in crate::presentation) black_hole_accretion_disk: Option<BlackHoleAccretionDisk>,
}

impl CentralObjectPresentationInput {
    pub(in crate::presentation::scene) fn scene_light_color(self) -> Color {
        self.effective_temperature_k.map_or(Color::WHITE, |temperature_k| {
            let [red, green, blue] = blackbody_color_srgb(temperature_k);
            Color::srgb(red, green, blue)
        })
    }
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
    let black_hole_accretion_disk = if body.kind == BodyKind::BlackHole {
        if body
            .black_hole_accretion_disk
            .is_some_and(|disk| !disk.is_valid())
        {
            return None;
        }
        body.black_hole_accretion_disk
    } else {
        if body.black_hole_accretion_disk.is_some() {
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
        profile_seed: surface_seed(system_seed, body.id, CENTRAL_OBJECT_PRESENTATION_VERSION),
        mass_kg: body.mass_kg,
        physical_radius_m: body.radius_m,
        intrinsic_luminosity_w,
        effective_temperature_k,
        emitted_luminosity_w: body.emitted_luminosity_w(),
        black_hole_accretion_disk,
    })
}
