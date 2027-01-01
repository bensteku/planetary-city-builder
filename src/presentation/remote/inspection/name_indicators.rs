use bevy::prelude::World;
use serde_json::{Value, json};

use super::super::super::ui::{IndicatorSubject, NameIndicatorState};

pub(super) fn name_indicator_state_json(world: &World) -> Value {
    let Some(state) = world.get_resource::<NameIndicatorState>() else {
        return json!([]);
    };

    let items: Vec<Value> = state
        .visible_indicators()
        .map(|entry| {
            let (subject_kind, subject_id) = match entry.subject {
                IndicatorSubject::System(system_id) => ("system", json!(system_id.0)),
                IndicatorSubject::Body(body_id) => ("body", json!(body_id)),
            };
            json!({
                "subject_kind": subject_kind,
                "subject_id": subject_id,
                "label": entry.label,
                "position_logical_px": [entry.position_logical_px.x, entry.position_logical_px.y],
                "size_logical_px": [entry.size_logical_px.x, entry.size_logical_px.y],
                "opacity": entry.opacity,
                "selected": entry.selected
            })
        })
        .collect();

    json!(items)
}
