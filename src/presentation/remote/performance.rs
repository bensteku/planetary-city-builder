use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::system::In,
    prelude::World,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::actions::ACTION_SCHEMA_VERSION;
use super::rejected;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PerformanceRequest {
    schema_version: u32,
}

pub(super) fn inspect_performance(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: PerformanceRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid performance request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }

    let Some(diagnostics) = world.get_resource::<DiagnosticsStore>() else {
        return Ok(rejected("frame-time diagnostics are not installed"));
    };
    let Some(frame_time) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME) else {
        return Ok(rejected("frame-time diagnostic is not registered"));
    };
    let frame_count = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_COUNT)
        .and_then(|diagnostic| diagnostic.value())
        .unwrap_or_default();
    let frame_times_ms = frame_time.values().copied().collect::<Vec<_>>();
    let first_frame_count = if frame_times_ms.is_empty() {
        None
    } else {
        Some((frame_count as u64).saturating_sub(frame_times_ms.len().saturating_sub(1) as u64))
    };

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "frame_count": frame_count,
        "frame_time_history_capacity": frame_time.get_max_history_length(),
        "first_frame_count": first_frame_count,
        "recent_frame_times_ms": frame_times_ms
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::{Diagnostic, DiagnosticMeasurement};
    use bevy::platform::time::Instant;

    #[test]
    fn query_rejects_missing_or_unsupported_requests() {
        let mut world = World::new();
        let missing = inspect_performance(In(None), &mut world).expect("JSON response");
        assert_eq!(missing["status"], "rejected");

        let unsupported = inspect_performance(
            In(Some(json!({ "schema_version": ACTION_SCHEMA_VERSION + 1 }))),
            &mut world,
        )
        .expect("JSON response");
        assert_eq!(unsupported["status"], "rejected");
    }

    #[test]
    fn query_rejects_worlds_without_frame_diagnostics() {
        let mut world = World::new();
        let response = inspect_performance(
            In(Some(json!({ "schema_version": ACTION_SCHEMA_VERSION }))),
            &mut world,
        )
        .expect("JSON response");

        assert_eq!(response["status"], "rejected");
        assert_eq!(
            response["message"],
            "frame-time diagnostics are not installed"
        );
    }

    #[test]
    fn query_returns_bounded_ordered_frame_samples_and_their_frame_range() {
        let now = Instant::now();
        let mut frame_time =
            Diagnostic::new(FrameTimeDiagnosticsPlugin::FRAME_TIME).with_max_history_length(3);
        for (index, value) in [16.0, 20.0, 32.0].into_iter().enumerate() {
            frame_time.add_measurement(DiagnosticMeasurement {
                time: now + std::time::Duration::from_millis(index as u64),
                value,
            });
        }
        let mut frame_count = Diagnostic::new(FrameTimeDiagnosticsPlugin::FRAME_COUNT)
            .with_max_history_length(0)
            .with_smoothing_factor(0.0);
        frame_count.add_measurement(DiagnosticMeasurement {
            time: now,
            value: 12.0,
        });
        let mut diagnostics = DiagnosticsStore::default();
        diagnostics.add(frame_time);
        diagnostics.add(frame_count);
        let mut world = World::new();
        world.insert_resource(diagnostics);

        let response = inspect_performance(
            In(Some(json!({ "schema_version": ACTION_SCHEMA_VERSION }))),
            &mut world,
        )
        .expect("query result is JSON-safe");

        assert_eq!(response["frame_count"], 12.0);
        assert_eq!(response["frame_time_history_capacity"], 3);
        assert_eq!(response["first_frame_count"], 10);
        assert_eq!(response["recent_frame_times_ms"], json!([16.0, 20.0, 32.0]));
    }
}
