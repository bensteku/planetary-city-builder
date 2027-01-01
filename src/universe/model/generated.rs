use serde::{Deserialize, Serialize};

use super::{
    BodyRecord, GenerationConfig, HabitabilityScreen, OrbitalFrameRecord, ResolvedGenerationConfig,
    SystemId,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedSystem {
    pub id: SystemId,
    /// Stored display name; the generation pipeline currently initializes it from `id`.
    pub name: String,
    pub seed: u64,
    pub generator_version: u32,
    /// Canonicalized input settings, including normalized profile weights.
    pub config: GenerationConfig,
    /// Effective distribution ranges and probabilities used by the generator.
    pub resolved_config: ResolvedGenerationConfig,
    pub frames: Vec<OrbitalFrameRecord>,
    /// Deterministic potential-habitability family grids and generated-planet assessments.
    pub habitability_screen: HabitabilityScreen,
    /// Canonical order is star, then each planet and its moons in slot order.
    pub bodies: Vec<BodyRecord>,
}
