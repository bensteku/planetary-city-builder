use bevy::prelude::{Entity, Resource, World};
use std::fmt;

use super::habitability_runtime::HabitabilityScreenRuntime;
use super::model::{
    BodyId, GeneratedSystem, GenerationConfig, OrbitalFrameId, ResolvedGenerationConfig, SystemId,
};

/// Generation provenance kept separately from Bevy's transient entity IDs.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct GeneratedSystemMetadata {
    pub id: SystemId,
    pub seed: u64,
    pub generator_version: u32,
    pub config: GenerationConfig,
    pub resolved_config: ResolvedGenerationConfig,
    pub frame_ids: Vec<OrbitalFrameId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallError {
    WorldAlreadyHasSystem {
        existing: SystemId,
        requested: SystemId,
    },
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldAlreadyHasSystem {
                existing,
                requested,
            } => write!(
                formatter,
                "world already contains system {}; cannot install system {}",
                existing.0, requested.0
            ),
        }
    }
}

impl std::error::Error for InstallError {}

/// Move authoritative records into a headless Bevy world and return their runtime entity mapping.
pub fn install_generated_system(
    world: &mut World,
    system: GeneratedSystem,
) -> Result<Vec<(BodyId, Entity)>, InstallError> {
    if let Some(existing) = world.get_resource::<GeneratedSystemMetadata>() {
        return Err(InstallError::WorldAlreadyHasSystem {
            existing: existing.id,
            requested: system.id,
        });
    }

    let metadata = GeneratedSystemMetadata {
        id: system.id,
        seed: system.seed,
        generator_version: system.generator_version,
        config: system.config,
        resolved_config: system.resolved_config,
        frame_ids: system.frames.iter().map(|frame| frame.id).collect(),
    };
    world.insert_resource(HabitabilityScreenRuntime::new(system.habitability_screen));
    for frame in system.frames {
        world.spawn(frame);
    }
    let entities = system
        .bodies
        .into_iter()
        .map(|body| {
            let id = body.id;
            (id, world.spawn(body).id())
        })
        .collect();
    world.insert_resource(metadata);
    Ok(entities)
}
