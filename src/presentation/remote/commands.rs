use bevy::ecs::system::In;
use serde::Deserialize;
use serde_json::{Value, json};
pub(super) mod describe;
pub(super) use describe::describe;

use super::super::actions::{ACTION_SCHEMA_VERSION, ActionQueue, ActionRequest, ScenarioRequest};

use super::{rejected, unknown_status};

pub(super) fn run_scenario(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let scenario: ScenarioRequest = match serde_json::from_value(params) {
        Ok(scenario) => scenario,
        Err(error) => return Ok(rejected(&format!("invalid scenario: {error}"))),
    };
    match queue.submit_scenario(scenario) {
        Ok(steps) => Ok(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "status": "queued",
            "steps": steps
        })),
        Err(error) => Ok(rejected(&error)),
    }
}

pub(super) fn submit_action(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: ActionRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid action request: {error}"))),
    };
    match queue.submit(request) {
        Ok(result) => Ok(serde_json::to_value(result).expect("action result is JSON-safe")),
        Err(error) => Ok(rejected(&error)),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRequest {
    schema_version: u32,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    request_ids: Vec<String>,
}

pub(super) fn command_status(
    In(params): In<Option<Value>>,
    queue: bevy::prelude::Res<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: StatusRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid status request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if let Some(request_id) = request.request_id {
        return Ok(queue.status(&request_id).map_or_else(
            || unknown_status(&request_id),
            |result| serde_json::to_value(result).expect("action result is JSON-safe"),
        ));
    }
    if request.request_ids.is_empty() || request.request_ids.len() > 128 {
        return Ok(rejected(
            "provide request_id or request_ids containing 1 to 128 ids",
        ));
    }
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "results": request.request_ids.iter().map(|request_id| {
            queue.status(request_id).map_or_else(
                || unknown_status(request_id),
                |result| serde_json::to_value(result).expect("action result is JSON-safe"),
            )
        }).collect::<Vec<_>>()
    }))
}
