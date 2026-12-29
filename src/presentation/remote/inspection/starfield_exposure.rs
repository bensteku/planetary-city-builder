use super::super::super::scene::StarfieldExposureState;
use serde_json::{Value, json};

pub(super) fn starfield_exposure_json(state: &StarfieldExposureState) -> Value {
    json!({
        "enabled": state.enabled,
        "gain": state.gain,
        "target_gain": state.target_gain,
        "brightness_pixel_pressure": state.pressure,
        "visible_source_count": state.visible_sources,
        "background_cues_rendered": state.background_cues_rendered,
        "reference_pressure": state.reference_pressure,
        "adaptation_seconds": state.adaptation_seconds,
        "minimum_gain": state.minimum_gain,
        "minimum_visible_intensity": state.minimum_visible_intensity
    })
}
