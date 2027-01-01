use bevy::prelude::World;
use serde_json::{Value, json};

use crate::presentation::ui::{IndicatorSubject, NameIndicatorState};

pub(super) fn name_indicator_state_json(world: &World) -> Value {
    let state = world.resource::<NameIndicatorState>();
    json!({
        "visible_count": state.displayed.len(),
        "visible": state.displayed.iter().map(|indicator| {
            let subject = match indicator.subject {
                IndicatorSubject::System(id) => json!({
                    "kind": "system",
                    "system_id": id.0
                }),
                IndicatorSubject::Body(id) => json!({
                    "kind": "body",
                    "body_id": id.to_string()
                }),
            };
            json!({
                "subject": subject,
                "screen_position_px": [
                    indicator.screen_position_px.x,
                    indicator.screen_position_px.y
                ],
                "alpha": indicator.alpha,
                "selected": indicator.active,
                "fading_out": indicator.fading_out
            })
        }).collect::<Vec<_>>()
    })
}
