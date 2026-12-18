use super::{
    appearance::{RingDisplayMaterial, SolarMappedMaterial},
    geometry::{MinorBodyShapeMeshCache, SharedRingMesh, SharedRingWakePatchMesh},
    setup::populate_presentation,
    state::{
        PendingSystemReplacement, PresentationState, RegenerationDiagnostics, SharedSphereMeshes,
        StarLight,
    },
};
use crate::presentation::{DisplayScale, actions::ActionQueue, navigation::NavigationState};
use crate::universe::GeneratedSystemMetadata;
use bevy::prelude::*;
use std::time::Instant;

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_pending_regeneration(
    mut commands: Commands,
    mut pending: ResMut<PendingSystemReplacement>,
    mut presentation: ResMut<PresentationState>,
    mut metadata: ResMut<GeneratedSystemMetadata>,
    mut navigation: ResMut<NavigationState>,
    display_scale: Res<DisplayScale>,
    mut diagnostics: ResMut<RegenerationDiagnostics>,
    sphere_meshes: Res<SharedSphereMeshes>,
    ring_mesh: Res<SharedRingMesh>,
    ring_wake_patch_mesh: Res<SharedRingWakePatchMesh>,
    mut minor_body_mesh_cache: ResMut<MinorBodyShapeMeshCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    mut ring_materials: ResMut<Assets<RingDisplayMaterial>>,
    star_lights: Query<Entity, With<StarLight>>,
    #[cfg(feature = "dev-control")] mut actions: ResMut<ActionQueue>,
    #[cfg(not(feature = "dev-control"))] _actions: ResMut<ActionQueue>,
) {
    let Some(replacement) = pending.0.take() else {
        return;
    };
    let replacement_start = Instant::now();
    diagnostics.previous_body_count = presentation.bodies.len();
    diagnostics.previous_frame_count = presentation.frames.len();
    diagnostics.reclaimed_material_count = presentation.bodies.len() + presentation.rings.len();

    for body in &presentation.bodies {
        commands.entity(body.domain_entity).despawn();
        commands.entity(body.proxy_entity).despawn();
        materials.remove(body.material.id());
    }
    for ring in &presentation.rings {
        commands.entity(ring.proxy_entity).despawn();
        commands.entity(ring.wake_patch_proxy_entity).despawn();
        ring_materials.remove(ring.material.id());
    }
    for frame in &presentation.frames {
        commands.entity(frame.domain_entity).despawn();
    }
    for entity in &star_lights {
        commands.entity(entity).despawn();
    }

    minor_body_mesh_cache.clear(&mut meshes);

    let system = replacement.system;
    *metadata = GeneratedSystemMetadata {
        id: system.id,
        seed: system.seed,
        generator_version: system.generator_version,
        config: system.config,
        resolved_config: system.resolved_config,
        frame_ids: system.frames.iter().map(|frame| frame.id).collect(),
    };
    let frames = system
        .frames
        .into_iter()
        .map(|frame| (commands.spawn(frame).id(), frame))
        .collect();
    let bodies = system
        .bodies
        .into_iter()
        .map(|body| {
            let entity = commands.spawn(body.clone()).id();
            (entity, body)
        })
        .collect();
    populate_presentation(
        &mut commands,
        &sphere_meshes,
        &ring_mesh.0,
        &ring_wake_patch_mesh.0,
        &mut meshes,
        &mut minor_body_mesh_cache,
        bodies,
        frames,
        metadata.seed,
        *display_scale,
        metadata.resolved_config.gas_giant_appearance,
        &mut materials,
        &mut ring_materials,
        &mut presentation,
    );
    diagnostics.current_body_count = presentation.bodies.len();
    diagnostics.current_frame_count = presentation.frames.len();
    diagnostics.replacement_ms = Some(replacement_start.elapsed().as_secs_f64() * 1_000.0);
    info!(
        "regenerated system {} with seed {}: {} bodies, {} orbital frames; generation {:.3} ms, replacement {:.3} ms",
        metadata.id.0,
        metadata.seed,
        diagnostics.current_body_count,
        diagnostics.current_frame_count,
        diagnostics.generation_ms.unwrap_or_default(),
        diagnostics.replacement_ms.unwrap_or_default(),
    );
    *navigation = NavigationState::default();

    #[cfg(feature = "dev-control")]
    actions.complete(replacement.request_id, replacement.action, Ok(()));

    #[cfg(not(feature = "dev-control"))]
    let _ = replacement.action;
}
