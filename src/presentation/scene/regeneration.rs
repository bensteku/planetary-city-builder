use super::{
    appearance::{
        AccretionDiskMaterial, PulsarBeamMaterial, RingDisplayMaterial, SolarMappedMaterial,
        StarAtmosphereMaterial, StarSurfaceMaterial,
    },
    geometry::{MinorBodyShapeMeshCache, SharedRingMesh},
    setup::populate_presentation,
    state::{
        PendingSystemReplacement, PresentationState, RegenerationDiagnostics, SharedSphereMeshes,
        StarLight,
    },
};
use crate::presentation::{DisplayScale, actions::ActionQueue, navigation::NavigationState};
use crate::universe::{GeneratedSystemMetadata, HabitabilityScreenRuntime};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::time::Instant;

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_pending_regeneration(
    mut commands: Commands,
    mut pending: ResMut<PendingSystemReplacement>,
    mut presentation: ResMut<PresentationState>,
    system_metadata: SystemMetadataParams,
    mut navigation: ResMut<NavigationState>,
    display_scale: Res<DisplayScale>,
    mut diagnostics: ResMut<RegenerationDiagnostics>,
    sphere_meshes: Res<SharedSphereMeshes>,
    ring_mesh: Res<SharedRingMesh>,
    mut minor_body_mesh_cache: ResMut<MinorBodyShapeMeshCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    star_materials: StarPresentationAssets,
    mut ring_materials: ResMut<Assets<RingDisplayMaterial>>,
    star_lights: Query<Entity, With<StarLight>>,
    #[cfg(feature = "dev-control")] mut actions: ResMut<ActionQueue>,
    #[cfg(not(feature = "dev-control"))] _actions: ResMut<ActionQueue>,
) {
    let StarPresentationAssets {
        surface: mut star_materials,
        atmosphere: mut star_atmosphere_materials,
        pulsar_beams: mut pulsar_beam_materials,
        accretion_disks: mut accretion_disk_materials,
    } = star_materials;
    let SystemMetadataParams {
        mut metadata,
        mut habitability_screen,
    } = system_metadata;
    let Some(replacement) = pending.0.take() else {
        return;
    };
    let replacement_start = Instant::now();
    diagnostics.previous_body_count = presentation.bodies.len();
    diagnostics.previous_frame_count = presentation.frames.len();
    diagnostics.reclaimed_material_count = presentation.rings.len()
        + presentation
            .bodies
            .iter()
            .map(|body| {
                usize::from(body.material.is_some())
                    + usize::from(body.star_surface_material.is_some())
                    + usize::from(body.pulsar_beam.is_some())
                    + usize::from(body.accretion_disk.is_some())
                    + body.star_atmosphere.as_ref().map_or(0, |_| 4)
            })
            .sum::<usize>();

    for body in &presentation.bodies {
        commands.entity(body.domain_entity).despawn();
        commands.entity(body.proxy_entity).despawn();
        if let Some(material) = &body.material {
            materials.remove(material.id());
        }
        if let Some(material) = &body.star_surface_material {
            star_materials.remove(material.id());
        }
        if let Some(beam) = &body.pulsar_beam {
            commands.entity(beam.proxy_entity).despawn();
            pulsar_beam_materials.remove(beam.material.id());
        }
        if let Some(disk) = &body.accretion_disk {
            commands.entity(disk.proxy_entity).despawn();
            accretion_disk_materials.remove(disk.material.id());
        }
        if let Some(effects) = &body.star_atmosphere {
            star_atmosphere_materials.remove(effects.strand_material.id());
            star_atmosphere_materials.remove(effects.chromosphere_material.id());
            star_atmosphere_materials.remove(effects.filament_material.id());
            star_atmosphere_materials.remove(effects.corona_material.id());
        }
    }
    for ring in &presentation.rings {
        commands.entity(ring.proxy_entity).despawn();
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
    habitability_screen.replace(system.habitability_screen);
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
        &mut meshes,
        &mut minor_body_mesh_cache,
        bodies,
        frames,
        metadata.seed,
        *display_scale,
        metadata.resolved_config.gas_giant_appearance,
        &mut materials,
        &mut star_materials,
        &mut star_atmosphere_materials,
        &mut pulsar_beam_materials,
        &mut accretion_disk_materials,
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

#[derive(SystemParam)]
pub(super) struct SystemMetadataParams<'w> {
    metadata: ResMut<'w, GeneratedSystemMetadata>,
    habitability_screen: ResMut<'w, HabitabilityScreenRuntime>,
}

#[derive(SystemParam)]
pub(super) struct StarPresentationAssets<'w> {
    pub(super) surface: ResMut<'w, Assets<StarSurfaceMaterial>>,
    pub(super) atmosphere: ResMut<'w, Assets<StarAtmosphereMaterial>>,
    pub(super) pulsar_beams: ResMut<'w, Assets<PulsarBeamMaterial>>,
    pub(super) accretion_disks: ResMut<'w, Assets<AccretionDiskMaterial>>,
}
