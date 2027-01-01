use crate::universe::{
    GeneratedSystem, GenerationConfig, GenerationError, GenerationProgress, GenerationStageStatus,
    NameListCatalog, SystemId, generate_system_with_name_catalog_and_progress,
    generate_system_with_progress,
};
use bevy::prelude::*;
use std::time::Instant;

pub(super) fn generate_system_with_console_progress(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
    catalog: Option<&NameListCatalog>,
) -> Result<GeneratedSystem, GenerationError> {
    info!(seed = seed, "system generation started");
    let mut stage_started_at = None;
    let mut report_progress = |progress: GenerationProgress| {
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
    };
    if let Some(catalog) = catalog {
        generate_system_with_name_catalog_and_progress(
            id,
            seed,
            config,
            catalog,
            &mut report_progress,
        )
    } else {
        generate_system_with_progress(id, seed, config, &mut report_progress)
    }
}
