use crate::universe::{
    GeneratedSystem, GenerationConfig, GenerationError, GenerationStageStatus, SystemId,
    generate_system_with_progress,
};
use bevy::prelude::*;
use std::time::Instant;

pub(super) fn generate_system_with_console_progress(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
) -> Result<GeneratedSystem, GenerationError> {
    info!(seed = seed, "system generation started");
    let mut stage_started_at = None;
    generate_system_with_progress(id, seed, config, |progress| {
        let stage = progress.stage;
        match progress.status {
            GenerationStageStatus::Started => {
                stage_started_at = Some(Instant::now());
                info!(
                    seed = seed,
                    stage = stage.id(),
                    label = stage.label(),
                    stage_index = progress.stage_index,
                    completed_stages = progress.completed_stages,
                    total_stages = progress.total_stages,
                    "system generation stage started"
                );
            }
            GenerationStageStatus::Completed => {
                let elapsed_ms = stage_started_at
                    .take()
                    .map_or(0.0, |started| started.elapsed().as_secs_f64() * 1_000.0);
                info!(
                    seed = seed,
                    stage = stage.id(),
                    label = stage.label(),
                    stage_index = progress.stage_index,
                    completed_stages = progress.completed_stages,
                    total_stages = progress.total_stages,
                    elapsed_ms = elapsed_ms,
                    "system generation stage completed"
                );
            }
            GenerationStageStatus::Failed => {
                let elapsed_ms = stage_started_at
                    .take()
                    .map_or(0.0, |started| started.elapsed().as_secs_f64() * 1_000.0);
                warn!(
                    seed = seed,
                    stage = stage.id(),
                    label = stage.label(),
                    stage_index = progress.stage_index,
                    completed_stages = progress.completed_stages,
                    total_stages = progress.total_stages,
                    elapsed_ms = elapsed_ms,
                    "system generation stage failed"
                );
            }
        }
    })
}
