#[cfg(feature = "dev-control")]
use std::collections::HashSet;
use std::collections::VecDeque;

use bevy::prelude::Resource;

use super::action::GameAction;
#[cfg(feature = "dev-control")]
use super::action::{
    ACTION_SCHEMA_VERSION, ActionRequest, CommandResult, CommandStatus, ScenarioRequest,
};

#[cfg(feature = "dev-control")]
const MAX_REQUEST_ID_BYTES: usize = 128;
const MAX_QUEUED_ACTIONS: usize = 256;
pub(crate) const MAX_ACTIONS_PER_FRAME: usize = 32;
#[cfg(feature = "dev-control")]
const MAX_ACTION_HISTORY: usize = 256;
#[cfg(feature = "dev-control")]
const MAX_SCENARIO_STEPS: usize = 128;
#[cfg(feature = "dev-control")]
const MAX_SCENARIO_WAIT_FRAMES: u16 = 3_600;

#[derive(Clone, Debug)]
pub(crate) struct QueuedAction {
    #[cfg(feature = "dev-control")]
    pub(crate) request_id: Option<String>,
    pub(crate) action: GameAction,
    wait_frames_before: u16,
}

#[derive(Resource, Default)]
pub(crate) struct ActionQueue {
    pending: VecDeque<QueuedAction>,
    #[cfg(feature = "dev-control")]
    history: VecDeque<CommandResult>,
}

impl ActionQueue {
    #[cfg(feature = "dev-control")]
    pub(crate) fn submit(&mut self, request: ActionRequest) -> Result<CommandResult, String> {
        if request.schema_version != ACTION_SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
                request.schema_version
            ));
        }
        let request_id = request.request_id.trim();
        if request_id.is_empty()
            || request_id != request.request_id
            || request_id.len() > MAX_REQUEST_ID_BYTES
        {
            return Err(format!(
                "request_id must contain 1 to {MAX_REQUEST_ID_BYTES} UTF-8 bytes without surrounding whitespace"
            ));
        }
        request.action.validate()?;
        if self.pending.iter().any(|queued| {
            queued
                .request_id
                .as_deref()
                .is_some_and(|queued_id| queued_id == request.request_id)
        }) || self
            .history
            .iter()
            .any(|result| result.request_id == request.request_id)
        {
            return Err(format!(
                "request_id {:?} was already used recently",
                request.request_id
            ));
        }
        if self.pending.len() >= MAX_QUEUED_ACTIONS {
            return Err(format!("action queue is full (limit {MAX_QUEUED_ACTIONS})"));
        }

        let result = CommandResult {
            schema_version: ACTION_SCHEMA_VERSION,
            request_id: request.request_id.clone(),
            status: CommandStatus::Queued,
            action: request.action,
            message: None,
        };
        self.pending.push_back(QueuedAction {
            request_id: Some(request.request_id),
            action: request.action,
            wait_frames_before: 0,
        });
        self.remember(result.clone());
        Ok(result)
    }

    pub(crate) fn push_local(&mut self, action: GameAction) {
        if self.pending.len() >= MAX_QUEUED_ACTIONS || action.validate().is_err() {
            return;
        }
        self.pending.push_back(QueuedAction {
            #[cfg(feature = "dev-control")]
            request_id: None,
            action,
            wait_frames_before: 0,
        });
    }

    pub(crate) fn push_local_front(&mut self, action: GameAction) -> bool {
        if self.pending.len() >= MAX_QUEUED_ACTIONS || action.validate().is_err() {
            return false;
        }
        self.pending.push_front(QueuedAction {
            #[cfg(feature = "dev-control")]
            request_id: None,
            action,
            wait_frames_before: 0,
        });
        true
    }

    pub(crate) fn push_existing_front(&mut self, command: QueuedAction) {
        // The command was just popped, so reinserting it cannot exceed the queue's prior length.
        self.pending.push_front(command);
    }

    pub(crate) fn pop_next_for_frame(&mut self) -> Option<QueuedAction> {
        let front = self.pending.front_mut()?;
        if front.wait_frames_before > 0 {
            front.wait_frames_before -= 1;
            return None;
        }
        self.pending.pop_front()
    }

    #[cfg(feature = "dev-control")]
    pub(crate) fn submit_scenario(
        &mut self,
        scenario: ScenarioRequest,
    ) -> Result<Vec<CommandResult>, String> {
        if scenario.schema_version != ACTION_SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
                scenario.schema_version
            ));
        }
        if scenario.scenario_id.trim().is_empty() || scenario.scenario_id.len() > 90 {
            return Err("scenario_id must contain 1 to 90 UTF-8 bytes".to_owned());
        }
        if scenario.steps.is_empty() || scenario.steps.len() > MAX_SCENARIO_STEPS {
            return Err(format!(
                "scenario must contain 1 to {MAX_SCENARIO_STEPS} steps"
            ));
        }
        if self.pending.len() + scenario.steps.len() > MAX_QUEUED_ACTIONS {
            return Err(format!(
                "scenario would exceed the action queue limit of {MAX_QUEUED_ACTIONS}"
            ));
        }

        let mut request_ids = HashSet::with_capacity(scenario.steps.len());
        let mut results = Vec::with_capacity(scenario.steps.len());
        for (index, step) in scenario.steps.iter().enumerate() {
            if step.wait_frames_before > MAX_SCENARIO_WAIT_FRAMES {
                return Err(format!(
                    "step {index} wait_frames_before exceeds {MAX_SCENARIO_WAIT_FRAMES}"
                ));
            }
            step.action.validate()?;
            let request_id = format!("{}/step-{index}", scenario.scenario_id);
            if request_id.len() > MAX_REQUEST_ID_BYTES {
                return Err(format!(
                    "generated request id for step {index} exceeds {MAX_REQUEST_ID_BYTES} bytes"
                ));
            }
            if self.pending.iter().any(|queued| {
                queued
                    .request_id
                    .as_deref()
                    .is_some_and(|queued_id| queued_id == request_id)
            }) || self
                .history
                .iter()
                .any(|result| result.request_id == request_id)
                || !request_ids.insert(request_id.clone())
            {
                return Err(format!(
                    "request id {request_id:?} was already used recently"
                ));
            }
            results.push(CommandResult {
                schema_version: ACTION_SCHEMA_VERSION,
                request_id,
                status: CommandStatus::Queued,
                action: step.action,
                message: None,
            });
        }

        for (step, result) in scenario.steps.into_iter().zip(results.iter().cloned()) {
            self.pending.push_back(QueuedAction {
                request_id: Some(result.request_id.clone()),
                action: step.action,
                wait_frames_before: step.wait_frames_before,
            });
            self.remember(result);
        }
        Ok(results)
    }

    #[cfg(feature = "dev-control")]
    pub(crate) fn complete(
        &mut self,
        request_id: Option<String>,
        action: GameAction,
        result: Result<(), String>,
    ) {
        let Some(request_id) = request_id else {
            return;
        };
        let Some(record) = self
            .history
            .iter_mut()
            .find(|record| record.request_id == request_id)
        else {
            return;
        };
        record.action = action;
        match result {
            Ok(()) => {
                record.status = CommandStatus::Completed;
                record.message = None;
            }
            Err(message) => {
                record.status = CommandStatus::Rejected;
                record.message = Some(message);
            }
        }
    }

    #[cfg(feature = "dev-control")]
    pub(crate) fn status(&self, request_id: &str) -> Option<&CommandResult> {
        self.history
            .iter()
            .find(|record| record.request_id == request_id)
    }

    #[cfg(feature = "dev-control")]
    pub(crate) fn pending_count(&self) -> usize {
        self.pending.len()
    }

    #[cfg(feature = "dev-control")]
    fn remember(&mut self, result: CommandResult) {
        if self.history.len() == MAX_ACTION_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(result);
    }
}

#[cfg(all(test, feature = "dev-control"))]
mod tests {
    use super::*;
    use crate::starfield::{
        STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
        StarfieldGenerationSettings,
    };
    use crate::universe::{GenerationConfig, GlobalUniverseSettings};

    fn global_settings() -> GlobalUniverseSettings {
        GlobalUniverseSettings::new(
            2,
            4,
            GenerationConfig::default(),
            StarfieldGenerationSettings {
                bounds: SphericalStarfieldBounds {
                    playable_radius_m: 1.0e6,
                    background_gap_m: 100.0,
                },
                source_count: 0,
                population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
                origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
                background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
            },
        )
        .expect("test global settings are valid")
    }

    #[test]
    fn offline_habitability_scenario_queues_the_shared_toggle_action() {
        let scenario: ScenarioRequest =
            serde_json::from_str(include_str!("../../../scenarios/habitability-overlay.json"))
                .expect("habitability scenario should match the shared action schema");
        let mut queue = ActionQueue::default();

        let results = queue.submit_scenario(scenario).unwrap();
        let queued = queue
            .pop_next_for_frame()
            .expect("scenario step should enter the action queue");

        assert_eq!(results.len(), 1);
        assert!(matches!(
            queued.action,
            GameAction::ToggleHabitabilityOverlay
        ));
        assert!(matches!(
            results[0].action,
            GameAction::ToggleHabitabilityOverlay
        ));
    }

    #[test]
    fn scenario_queues_global_universe_rebuild_through_the_shared_action() {
        let settings = global_settings();
        let scenario: ScenarioRequest = serde_json::from_value(serde_json::json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "scenario_id": "rebuild-world",
            "steps": [{
                "action": {
                    "type": "rebuild_global_universe",
                    "world_seed": 7_312,
                    "settings": settings
                }
            }]
        }))
        .expect("global rebuild scenario matches the shared action schema");
        let mut queue = ActionQueue::default();

        let result = queue
            .submit_scenario(scenario)
            .expect("global rebuild scenario is valid");
        let queued = queue
            .pop_next_for_frame()
            .expect("global rebuild enters the shared action queue");

        assert_eq!(result.len(), 1);
        assert!(matches!(
            queued.action,
            GameAction::RebuildGlobalUniverse {
                world_seed: 7_312,
                settings: queued_settings
            } if queued_settings == settings
        ));
    }
}
