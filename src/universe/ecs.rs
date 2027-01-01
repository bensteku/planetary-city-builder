use bevy::prelude::{Entity, Resource, World};
use std::fmt;

use super::global::GlobalUniverse;
use super::habitability_runtime::HabitabilityScreenRuntime;
use super::model::{
    BodyId, BodyRecord, GeneratedSystem, GenerationConfig, HabitabilityScreen, OrbitalFrameId,
    OrbitalFrameRecord, ResolvedGenerationConfig, SystemId,
};

/// Generation provenance kept separately from Bevy's transient entity IDs.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct GeneratedSystemMetadata {
    pub id: SystemId,
    pub name: String,
    pub seed: u64,
    pub generator_version: u32,
    pub config: GenerationConfig,
    pub resolved_config: ResolvedGenerationConfig,
    pub frame_ids: Vec<OrbitalFrameId>,
}

struct SystemInstallData {
    id: SystemId,
    name: String,
    seed: u64,
    generator_version: u32,
    config: GenerationConfig,
    resolved_config: ResolvedGenerationConfig,
    frames: Vec<OrbitalFrameRecord>,
    habitability_screen: HabitabilityScreen,
    bodies: Vec<BodyRecord>,
}

impl From<GeneratedSystem> for SystemInstallData {
    fn from(system: GeneratedSystem) -> Self {
        Self {
            id: system.id,
            name: system.name,
            seed: system.seed,
            generator_version: system.generator_version,
            config: system.config,
            resolved_config: system.resolved_config,
            frames: system.frames,
            habitability_screen: system.habitability_screen,
            bodies: system.bodies,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InstallError {
    GlobalUniverseNotInstalled,
    UnknownSystemId(SystemId),
    WorldAlreadyHasSystem {
        existing: SystemId,
        requested: SystemId,
    },
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GlobalUniverseNotInstalled => {
                formatter.write_str("cannot install a global system before global universe state")
            }
            Self::UnknownSystemId(id) => {
                write!(formatter, "global universe has no system with ID {}", id.0)
            }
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
    ensure_scene_is_empty(world, system.id)?;
    Ok(install_system_data(world, system.into()))
}

/// Copy one selected global record into transient ECS entities while retaining the catalog record.
pub fn install_global_system(
    world: &mut World,
    system_id: SystemId,
) -> Result<Vec<(BodyId, Entity)>, InstallError> {
    ensure_scene_is_empty(world, system_id)?;
    let data = {
        let universe = world
            .get_resource::<GlobalUniverse>()
            .ok_or(InstallError::GlobalUniverseNotInstalled)?;
        let system = universe
            .system(system_id)
            .ok_or(InstallError::UnknownSystemId(system_id))?
            .system();
        SystemInstallData {
            id: system.id,
            name: system.name.clone(),
            seed: system.seed,
            generator_version: system.generator_version,
            config: system.config.clone(),
            resolved_config: system.resolved_config.clone(),
            frames: system.frames.clone(),
            habitability_screen: system.habitability_screen.clone(),
            bodies: system.bodies.clone(),
        }
    };

    Ok(install_system_data(world, data))
}

fn ensure_scene_is_empty(world: &World, requested: SystemId) -> Result<(), InstallError> {
    if let Some(existing) = world.get_resource::<GeneratedSystemMetadata>() {
        return Err(InstallError::WorldAlreadyHasSystem {
            existing: existing.id,
            requested,
        });
    }
    Ok(())
}

fn install_system_data(world: &mut World, data: SystemInstallData) -> Vec<(BodyId, Entity)> {
    let metadata = GeneratedSystemMetadata {
        id: data.id,
        name: data.name,
        seed: data.seed,
        generator_version: data.generator_version,
        config: data.config,
        resolved_config: data.resolved_config,
        frame_ids: data.frames.iter().map(|frame| frame.id).collect(),
    };
    world.insert_resource(HabitabilityScreenRuntime::new(data.habitability_screen));
    for frame in data.frames {
        world.spawn(frame);
    }
    let entities = data
        .bodies
        .into_iter()
        .map(|body| {
            let id = body.id;
            (id, world.spawn(body).id())
        })
        .collect();
    world.insert_resource(metadata);
    entities
}
