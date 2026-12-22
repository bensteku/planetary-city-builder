use serde_json::{Value, json};

use crate::presentation::scene::PresentationState;

pub(super) fn render_frame_json(presentation: &PresentationState) -> Value {
    json!({
        "origin_display": presentation.render_frame.origin_display.to_array(),
        "origin_physical_m": presentation.render_frame.origin_physical_m.to_array(),
        "physical_mapping_active": presentation.render_frame.physical_mapping_active,
        "camera_local_transform": {
            "position": presentation.render_frame.camera_local_transform.translation.to_array(),
            "rotation_xyzw": presentation.render_frame.camera_local_transform.rotation.to_array()
        }
    })
}

pub(super) fn system_display_position(
    mapped_system_position: Option<bevy::math::DVec3>,
) -> Option<[f64; 3]> {
    mapped_system_position.map(|position| position.to_array())
}
