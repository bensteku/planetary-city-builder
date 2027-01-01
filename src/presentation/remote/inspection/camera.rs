use serde_json::{Value, json};

use crate::presentation::{DisplayScale, navigation::NavigationState};
use bevy::prelude::Transform;

pub(super) fn camera_state_json(
    navigation: &NavigationState,
    camera_transform: Option<Transform>,
) -> Value {
    json!({
        "target": [navigation.pose.target.x, navigation.pose.target.y, navigation.pose.target.z],
        "yaw_rad": navigation.pose.yaw_rad,
        "pitch_rad": navigation.pose.pitch_rad,
        "distance": navigation.pose.distance,
        "aim_body_id": navigation.camera_aim_body_id(),
        "overview_maximum_distance_display_units": navigation.overview_max_distance(),
        "at_overview_maximum_zoom_out": navigation.is_at_overview_max_distance(),
        "world_transform": camera_transform.map(|transform| json!({
            "position": transform.translation.to_array(),
            "rotation_xyzw": transform.rotation.to_array(),
            "forward": transform.forward().as_vec3().to_array(),
            "up": transform.up().as_vec3().to_array()
        }))
    })
}

pub(super) fn scale_state_json(display_scale: DisplayScale) -> Value {
    let [adaptive_weight, presentation_weight, physical_weight] = display_scale.profile_weights();
    json!({
        "mode": display_scale.mode(),
        "preferred_mode": display_scale.preferred_mode(),
        "adaptive_forced": display_scale.adaptive_forced(),
        "mode_transition_progress": display_scale.mode_transition_progress(),
        "mode_transition_duration_seconds": DisplayScale::MODE_TRANSITION_DURATION_SECONDS,
        "profile_weights": {
            "adaptive": adaptive_weight,
            "presentation": presentation_weight,
            "physical": physical_weight
        },
        "physical_blend": display_scale.blend(),
        "adaptive_context_spacing_scale": display_scale.adaptive_context_spacing_scale()
    })
}
