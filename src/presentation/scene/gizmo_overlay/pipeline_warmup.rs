use bevy::{
    camera::visibility::RenderLayers,
    pbr::SpecializedMaterialPipelineCache,
    prelude::*,
    render::{
        camera::ExtractedCamera,
        render_resource::{CachedPipelineState, PipelineCache},
        view::{ExtractedView, RetainedViewEntity},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use super::super::interstellar_view::INTERSTELLAR_RENDER_LAYER;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PipelineReadinessCounts {
    total: usize,
    queued: usize,
    creating: usize,
}

#[derive(Resource, Clone)]
pub(in crate::presentation::scene) struct OverlayPipelineWarmupSignal(Arc<AtomicBool>);

impl OverlayPipelineWarmupSignal {
    pub(super) fn new(ready: bool) -> Self {
        Self(Arc::new(AtomicBool::new(ready)))
    }

    pub(in crate::presentation::scene) fn is_ready(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn mark_ready(&self) {
        self.0.store(true, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct WarmupReadiness {
    stable_pipeline_count: Option<usize>,
    stable_ready_frames: u8,
}

const OVERLAY_PIPELINE_WARMUP_STABLE_FRAMES: u8 = 6;

pub(super) fn update_interstellar_overlay_pipeline_warmup(
    views: Query<(&ExtractedView, &ExtractedCamera, &RenderLayers)>,
    pipeline_cache: Res<PipelineCache>,
    specialized_materials: Res<SpecializedMaterialPipelineCache>,
    warmup_signal: Res<OverlayPipelineWarmupSignal>,
    mut readiness: Local<WarmupReadiness>,
) {
    if warmup_signal.is_ready() {
        return;
    }
    let interstellar_layer = RenderLayers::layer(INTERSTELLAR_RENDER_LAYER);
    let Some((view, _, _)) = views
        .iter()
        .find(|(_, camera, layers)| camera.order == 2 && layers.intersects(&interstellar_layer))
    else {
        readiness.stable_pipeline_count = None;
        readiness.stable_ready_frames = 0;
        return;
    };
    let counts = pipeline_readiness_counts(
        view.retained_view_entity,
        &pipeline_cache,
        &specialized_materials,
    );
    if counts.total > 0 && counts.queued == 0 && counts.creating == 0 {
        if readiness.stable_pipeline_count == Some(counts.total) {
            readiness.stable_ready_frames = readiness.stable_ready_frames.saturating_add(1);
        } else {
            readiness.stable_pipeline_count = Some(counts.total);
            readiness.stable_ready_frames = 1;
        }
        if readiness.stable_ready_frames >= OVERLAY_PIPELINE_WARMUP_STABLE_FRAMES {
            warmup_signal.mark_ready();
        }
    } else {
        readiness.stable_pipeline_count = Some(counts.total);
        readiness.stable_ready_frames = 0;
    }
}

fn pipeline_readiness_counts(
    view_entity: RetainedViewEntity,
    pipeline_cache: &PipelineCache,
    specialized_materials: &SpecializedMaterialPipelineCache,
) -> PipelineReadinessCounts {
    let mut counts = PipelineReadinessCounts::default();
    if let Some(view_pipelines) = specialized_materials.get(&view_entity) {
        for pipeline_id in view_pipelines.values() {
            counts.total += 1;
            match pipeline_cache.get_render_pipeline_state(*pipeline_id) {
                CachedPipelineState::Queued => counts.queued += 1,
                CachedPipelineState::Creating(_) => counts.creating += 1,
                CachedPipelineState::Ok(_) | CachedPipelineState::Err(_) => {}
            }
        }
    }
    counts
}
