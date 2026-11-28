#[cfg(feature = "dev-control")]
use std::collections::HashSet;
use std::collections::VecDeque;

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use crate::universe::{
    BodyId, GenerationConfig, MAX_BODY_MASS_KG, MAX_BODY_RADIUS_M, MIN_BODY_RADIUS_M,
    OrbitElements, OrbitalFrameId, SpinState,
};

use super::ScaleMode;

#[cfg(feature = "dev-control")]
pub(crate) const ACTION_SCHEMA_VERSION: u32 = 2;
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
const MAX_POINTER_DELTA_PX: f32 = 100_000.0;
const MAX_ZOOM_STEPS: f32 = 1_000.0;
const MAX_AMBIENT_BRIGHTNESS: f32 = 10_000.0;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "dev-control")]
pub(crate) struct ActionRequest {
    pub(crate) schema_version: u32,
    pub(crate) request_id: String,
    pub(crate) action: GameAction,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "dev-control")]
pub(crate) struct ScenarioRequest {
    pub(crate) schema_version: u32,
    pub(crate) scenario_id: String,
    pub(crate) steps: Vec<ScenarioStep>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "dev-control")]
pub(crate) struct ScenarioStep {
    #[serde(default)]
    pub(crate) wait_frames_before: u16,
    pub(crate) action: GameAction,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum GameAction {
    OrbitCamera {
        delta_physical_px: [f32; 2],
    },
    PanCamera {
        delta_physical_px: [f32; 2],
    },
    ZoomCamera {
        wheel_steps: f32,
    },
    FocusBody {
        body_id: BodyId,
    },
    ReturnToOverview,
    ClearSelection,
    CycleScaleMode,
    CycleSimulationSpeed,
    CycleCloudWindSpeedMultiplier,
    SetScaleMode {
        mode: ScaleMode,
    },
    PauseTime,
    ResumeTime,
    SetSimulationTime {
        elapsed_seconds: f64,
    },
    SetAmbientLight {
        color_srgb: [f32; 3],
        brightness: f32,
    },
    SetBodyMass {
        body_id: BodyId,
        mass_kg: f64,
    },
    SetBodyRadius {
        body_id: BodyId,
        radius_m: f64,
    },
    SetStarLuminosity {
        body_id: BodyId,
        luminosity_w: f64,
    },
    SetBodySpin {
        body_id: BodyId,
        spin: SpinState,
    },
    SetBodyOrbit {
        body_id: BodyId,
        orbit: OrbitElements,
    },
    SetFrameOrbit {
        frame_id: OrbitalFrameId,
        orbit: OrbitElements,
    },
    SetFramePairOrbit {
        frame_id: OrbitalFrameId,
        orbit: OrbitElements,
    },
    RegenerateSystem {
        seed: u64,
        config: GenerationConfig,
    },
}

impl GameAction {
    pub(crate) fn validate(self) -> Result<(), String> {
        match self {
            Self::OrbitCamera { delta_physical_px } | Self::PanCamera { delta_physical_px } => {
                if delta_physical_px.into_iter().all(|component| {
                    component.is_finite() && component.abs() <= MAX_POINTER_DELTA_PX
                }) {
                    Ok(())
                } else {
                    Err(format!(
                        "pointer deltas must be finite and at most {MAX_POINTER_DELTA_PX} physical pixels"
                    ))
                }
            }
            Self::ZoomCamera { wheel_steps }
                if wheel_steps.is_finite() && wheel_steps.abs() <= MAX_ZOOM_STEPS =>
            {
                Ok(())
            }
            Self::ZoomCamera { .. } => Err(format!(
                "zoom steps must be finite and at most {MAX_ZOOM_STEPS} in magnitude"
            )),
            Self::FocusBody { .. }
            | Self::ReturnToOverview
            | Self::ClearSelection
            | Self::CycleScaleMode
            | Self::CycleSimulationSpeed
            | Self::CycleCloudWindSpeedMultiplier
            | Self::SetScaleMode { .. }
            | Self::PauseTime
            | Self::ResumeTime => Ok(()),
            Self::SetAmbientLight {
                color_srgb,
                brightness,
            } if color_srgb
                .into_iter()
                .all(|component| component.is_finite() && (0.0..=1.0).contains(&component))
                && brightness.is_finite()
                && (0.0..=MAX_AMBIENT_BRIGHTNESS).contains(&brightness) =>
            {
                Ok(())
            }
            Self::SetAmbientLight { .. } => Err(format!(
                "ambient color components must be in 0..=1 and brightness must be in 0..={MAX_AMBIENT_BRIGHTNESS}"
            )),
            Self::SetSimulationTime { elapsed_seconds }
                if elapsed_seconds.is_finite() && elapsed_seconds >= 0.0 =>
            {
                Ok(())
            }
            Self::SetSimulationTime { .. } => {
                Err("elapsed_seconds must be finite and nonnegative".to_owned())
            }
            Self::SetBodyMass { mass_kg, .. }
                if mass_kg.is_finite() && mass_kg > 0.0 && mass_kg <= MAX_BODY_MASS_KG =>
            {
                Ok(())
            }
            Self::SetBodyMass { .. } => Err(format!(
                "mass_kg must be positive and at most {MAX_BODY_MASS_KG}"
            )),
            Self::SetBodyRadius { radius_m, .. }
                if radius_m.is_finite()
                    && (MIN_BODY_RADIUS_M..=MAX_BODY_RADIUS_M).contains(&radius_m) =>
            {
                Ok(())
            }
            Self::SetBodyRadius { .. } => Err(format!(
                "radius_m must be between {MIN_BODY_RADIUS_M} and {MAX_BODY_RADIUS_M} meters"
            )),
            Self::SetStarLuminosity { luminosity_w, .. }
                if luminosity_w.is_finite() && luminosity_w > 0.0 =>
            {
                Ok(())
            }
            Self::SetStarLuminosity { .. } => {
                Err("luminosity_w must be finite and positive".to_owned())
            }
            Self::SetBodySpin { spin, .. } if spin.is_valid() => Ok(()),
            Self::SetBodySpin { .. } => {
                Err("spin pole must be a unit vector and rotation values must be finite".to_owned())
            }
            Self::SetBodyOrbit { orbit, .. } if orbit.is_valid() => Ok(()),
            Self::SetBodyOrbit { .. } => {
                Err("orbit elements are outside supported bounds".to_owned())
            }
            Self::SetFrameOrbit { orbit, .. } if orbit.is_valid() => Ok(()),
            Self::SetFrameOrbit { .. } => {
                Err("orbit elements are outside supported bounds".to_owned())
            }
            Self::SetFramePairOrbit { orbit, .. } if orbit.is_valid() => Ok(()),
            Self::SetFramePairOrbit { .. } => {
                Err("orbit elements are outside supported bounds".to_owned())
            }
            Self::RegenerateSystem { config, .. } => config
                .validate()
                .map_err(|error| format!("invalid generation config: {error}")),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[cfg(feature = "dev-control")]
#[serde(rename_all = "snake_case")]
pub(crate) enum CommandStatus {
    Queued,
    Completed,
    Rejected,
}

#[derive(Clone, Debug, Serialize)]
#[cfg(feature = "dev-control")]
pub(crate) struct CommandResult {
    pub(crate) schema_version: u32,
    pub(crate) request_id: String,
    pub(crate) status: CommandStatus,
    pub(crate) action: GameAction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) message: Option<String>,
}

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
