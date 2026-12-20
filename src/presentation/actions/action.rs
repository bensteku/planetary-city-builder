use serde::{Deserialize, Serialize};

use crate::universe::{
    BodyId, GenerationConfig, MAX_BODY_MASS_KG, MAX_BODY_RADIUS_M, MIN_BODY_RADIUS_M,
    OrbitElements, OrbitalFrameId, SpinState,
};

use super::super::ScaleMode;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RingWakeDebugMode {
    #[default]
    Off,
    Flow,
    Jacobian,
    InverseResidual,
}

impl RingWakeDebugMode {
    pub(crate) fn cycle(self) -> Self {
        match self {
            Self::Off => Self::Flow,
            Self::Flow => Self::Jacobian,
            Self::Jacobian => Self::InverseResidual,
            Self::InverseResidual => Self::Off,
        }
    }

    pub(crate) fn shader_value(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Flow => 1.0,
            Self::Jacobian => 2.0,
            Self::InverseResidual => 3.0,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Flow => "flow",
            Self::Jacobian => "jacobian",
            Self::InverseResidual => "inverse_residual",
        }
    }
}

#[cfg(feature = "dev-control")]
pub(crate) const ACTION_SCHEMA_VERSION: u32 = 2;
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
    LookAtBody {
        body_id: BodyId,
    },
    CycleMajorBodyLookTarget,
    RegenerateMinorBodyAppearance {
        body_id: BodyId,
    },
    ReturnToOverview,
    ClearSelection,
    ToggleUiOverlays,
    CycleScaleMode,
    CycleSimulationSpeed,
    CycleCloudWindSpeedMultiplier,
    CycleRingWakeDebugMode,
    SetScaleMode {
        mode: ScaleMode,
    },
    SetRingWakeDebugMode {
        mode: RingWakeDebugMode,
    },
    TogglePause,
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
            | Self::LookAtBody { .. }
            | Self::CycleMajorBodyLookTarget
            | Self::RegenerateMinorBodyAppearance { .. }
            | Self::ReturnToOverview
            | Self::ClearSelection
            | Self::ToggleUiOverlays
            | Self::CycleScaleMode
            | Self::CycleSimulationSpeed
            | Self::CycleCloudWindSpeedMultiplier
            | Self::CycleRingWakeDebugMode
            | Self::SetScaleMode { .. }
            | Self::SetRingWakeDebugMode { .. }
            | Self::TogglePause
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
