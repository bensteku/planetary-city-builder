use serde_json::{Value, json};

use crate::presentation::scene::CentralObjectPresentationInput;

pub(super) fn central_object_presentation_json(
    input: Option<CentralObjectPresentationInput>,
) -> Option<Value> {
    input.map(|object| {
        let emission_source = if object.kind == crate::universe::BodyKind::BlackHole {
            if object.black_hole_accretion_disk.is_some() {
                "accretion_disk"
            } else {
                "none"
            }
        } else {
            "intrinsic"
        };
        json!({
            "object_kind": object.kind.as_str(),
            "profile_version": object.profile_version,
            "profile_seed": object.profile_seed,
            "mass_kg": object.mass_kg,
            "physical_radius_m": object.physical_radius_m,
            "intrinsic_luminosity_w": object.intrinsic_luminosity_w,
            "effective_temperature_k": object.effective_temperature_k,
            "effective_temperature_source": if object.effective_temperature_k.is_some() {
                "derived_from_intrinsic_luminosity_and_radius"
            } else {
                "not_applicable_no_photosphere"
            },
            "emitted_luminosity_w": object.emitted_luminosity_w,
            "presentation_illumination_luminosity_w": object.presentation_illumination_luminosity_w,
            "emission_source": emission_source,
            "black_hole_accretion_disk": object.black_hole_accretion_disk
        })
    })
}
