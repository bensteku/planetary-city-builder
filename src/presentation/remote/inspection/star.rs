use serde_json::{Value, json};

use crate::presentation::scene::StarPresentationInput;

pub(super) fn star_presentation_json(input: Option<StarPresentationInput>) -> Option<Value> {
    input.map(|star| {
        json!({
            "appearance_version": star.appearance_version,
            "appearance_seed": star.appearance_seed,
            "derived_mk_class": star.derived_mk_class.map(|classification| json!({
                "label": classification.to_string(),
                "spectral_class": classification.spectral_type.class.to_string(),
                "subtype": classification.spectral_type.subtype.value(),
                "luminosity_class": classification.luminosity_class.to_string(),
                "source": "current_physical_record",
                "physical_basis": {
                    "mass_kg": star.mass_kg,
                    "radius_m": star.radius_m,
                    "luminosity_w": star.luminosity_w,
                    "effective_temperature_k": star.effective_temperature_k
                }
            })),
            "radius_m": star.radius_m,
            "luminosity_w": star.luminosity_w,
            "effective_temperature_k": star.effective_temperature_k,
            "effective_temperature_source": "derived_from_luminosity_and_radius",
            "color_mapping_temperature_k": star.color_mapping_temperature_k,
            "blackbody_color_srgb": star.blackbody_color_srgb,
            "visual_profile": {
                "profile_version": star.visual_profile.version,
                "rotation_period_days": star.visual_profile.rotation_period_days,
                "convective_activity": star.visual_profile.convective_activity,
                "magnetic_activity": star.visual_profile.magnetic_activity,
                "granulation_scale": star.visual_profile.granulation_scale,
                "granulation_contrast": star.visual_profile.granulation_contrast,
                "spot_coverage_multiplier": star.visual_profile.spot_coverage_multiplier,
                "event_rate": star.visual_profile.event_rate,
                "texture_rate": star.visual_profile.texture_rate
            }
        })
    })
}
