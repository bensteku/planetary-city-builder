use super::marker_catalog::{InterstellarMarkerMaterialCache, SystemMarker};
use super::{
    INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE, INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
    INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE, INTERSTELLAR_RENDER_LAYER, InterstellarViewState,
    marker_catalog::SystemMarkerDerivation,
};
use crate::presentation::scene::{
    accretion_disk_setup::{INTERSTELLAR_DISK_EXTENT_IN_BODY_RADII, spawn_accretion_disk_proxy},
    appearance::{
        AccretionDiskMaterial, AccretionDiskVisualProfile, NeutronStarPulsarProfile,
        PulsarBeamMaterial, SolarMappedMaterial, StarAtmosphereMaterial, StarSurfaceMaterial,
        maximum_planetary_inclination_rad, pulsar_beam_material, surface_appearance,
        update_accretion_disk_material, update_pulsar_beam_material,
    },
    central_object_render::{
        central_object_surface_materials, central_system_luminosity_w, spawn_star_atmosphere,
    },
    gizmo_overlay::SystemGizmoOverlayCamera,
    state::{SharedSphereMeshes, SystemCamera},
};
use crate::universe::{BodyKind, GlobalSystemRecord, SandboxClock};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers},
    light::NotShadowCaster,
    prelude::*,
};

#[derive(Component)]
pub(in crate::presentation::scene) struct InterstellarPulsarBeam {
    profile: NeutronStarPulsarProfile,
    profile_seed: u64,
    material: Handle<PulsarBeamMaterial>,
}

#[derive(Component)]
pub(in crate::presentation::scene) struct InterstellarAccretionDisk {
    profile: AccretionDiskVisualProfile,
    material: Handle<AccretionDiskMaterial>,
}

pub(in crate::presentation::scene) fn update_marker_pulsar_beams(
    clock: Res<SandboxClock>,
    mut materials: ResMut<Assets<PulsarBeamMaterial>>,
    mut beams: Query<(&InterstellarPulsarBeam, &mut Transform)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    for (beam, mut transform) in &mut beams {
        let orientation = beam
            .profile
            .presentation_orientation_at_elapsed_seconds(elapsed_seconds);
        transform.rotation = Quat::from_xyzw(
            orientation.x as f32,
            orientation.y as f32,
            orientation.z as f32,
            orientation.w as f32,
        );
        update_pulsar_beam_material(
            &mut materials,
            &beam.material,
            beam.profile,
            beam.profile_seed,
            elapsed_seconds,
            INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
            1.0,
        );
    }
}

pub(in crate::presentation::scene) fn update_marker_accretion_disks(
    clock: Res<SandboxClock>,
    mut materials: ResMut<Assets<AccretionDiskMaterial>>,
    view_state: Res<InterstellarViewState>,
    system_camera: Single<&GlobalTransform, With<SystemCamera>>,
    interstellar_camera: Single<&GlobalTransform, With<SystemGizmoOverlayCamera>>,
    disks: Query<(&InterstellarAccretionDisk, &GlobalTransform)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    let rendering_camera = if view_state.source_blend_progress().is_some() {
        *interstellar_camera
    } else {
        *system_camera
    };
    let camera_position = rendering_camera.translation();
    for (disk, disk_transform) in &disks {
        if disk_transform.scale().min_element() <= f32::EPSILON {
            continue;
        }
        // The shader expects camera coordinates in the unit-volume proxy after parent and child
        // scale/rotation, including the marker's current transition transform.
        let camera_local =
            Mat4::from(disk_transform.affine().inverse()).transform_point3(camera_position);
        if !camera_local.is_finite() {
            continue;
        }
        update_accretion_disk_material(
            &mut materials,
            &disk.material,
            disk.profile,
            elapsed_seconds,
            camera_local,
        );
    }
}

pub(super) struct MarkerRenderAssets<'a> {
    pub(super) sphere_meshes: &'a SharedSphereMeshes,
    pub(super) solar_mapped: &'a mut Assets<SolarMappedMaterial>,
    pub(super) star_surface: &'a mut Assets<StarSurfaceMaterial>,
    pub(super) star_atmosphere: &'a mut Assets<StarAtmosphereMaterial>,
    pub(super) pulsar_beams: &'a mut Assets<PulsarBeamMaterial>,
    pub(super) accretion_disks: &'a mut Assets<AccretionDiskMaterial>,
}

pub(super) fn spawn_central_object_marker(
    commands: &mut Commands,
    record: &GlobalSystemRecord,
    marker: &SystemMarkerDerivation,
    component: &crate::presentation::scene::appearance::SystemCenterMarkerComponent,
    component_position: Vec3,
    component_rotation: Quat,
    component_radius: f32,
    visible: bool,
    assets: &mut MarkerRenderAssets<'_>,
    material_cache: &mut InterstellarMarkerMaterialCache,
) -> bool {
    let system = record.system();
    let Some(body) = system
        .bodies
        .iter()
        .find(|body| body.id == component.body_id)
    else {
        return false;
    };
    let stellar_luminosity_w = central_system_luminosity_w(system.bodies.iter());
    let maximum_inclination_rad = maximum_planetary_inclination_rad(system.bodies.iter());
    let body_appearance = surface_appearance(
        system.seed,
        body,
        stellar_luminosity_w,
        system.resolved_config.gas_giant_appearance,
    );
    let surface = central_object_surface_materials(
        system.seed,
        body,
        body_appearance,
        maximum_inclination_rad,
        assets.solar_mapped,
        assets.star_surface,
    );
    let base_transform = Transform::from_translation(component_position)
        .with_rotation(component_rotation)
        .with_scale(Vec3::splat(component_radius));
    let entity = commands
        .spawn((
            Name::new(format!(
                "interstellar system {:?} central object {:?}",
                marker.system_id, component.body_id
            )),
            SystemMarker {
                system_id: marker.system_id,
                body_id: component.body_id,
                base_transform,
                base_scale: component_radius,
            },
            Mesh3d(assets.sphere_meshes.levels[0].clone()),
            RenderLayers::layer(INTERSTELLAR_RENDER_LAYER),
            NotShadowCaster,
            base_transform,
            if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
        ))
        .id();
    if let Some(material) = &surface.standard {
        commands
            .entity(entity)
            .insert(MeshMaterial3d(material.clone()));
        material_cache.solar_mapped.push(material.clone());
    } else if let Some(material) = &surface.star {
        commands
            .entity(entity)
            .insert(MeshMaterial3d(material.clone()));
        material_cache.star_surface.push(material.clone());
    }
    if let Some(star_input) = surface.star_input {
        let atmosphere = spawn_star_atmosphere(
            commands,
            entity,
            component.body_id,
            assets.sphere_meshes,
            star_input,
            assets.star_atmosphere,
            RenderLayers::layer(INTERSTELLAR_RENDER_LAYER),
        );
        material_cache.star_atmosphere.extend([
            atmosphere.strand_material,
            atmosphere.chromosphere_material,
            atmosphere.filament_material,
            atmosphere.corona_material,
        ]);
    }
    if let Some(central_input) = surface.central_input {
        if body.kind == BodyKind::NeutronStar
            && let Some(profile) = surface.pulsar_profile
        {
            let interstellar_beam_profile =
                crate::presentation::scene::appearance::NeutronStarPulsarProfile {
                    beam_max_phase_delay_periods: profile.beam_max_phase_delay_periods
                        * INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE,
                    beam_irregularity_fraction: profile.beam_irregularity_fraction
                        * INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE,
                    ..profile
                };
            let material = assets.pulsar_beams.add(pulsar_beam_material(
                interstellar_beam_profile,
                central_input.profile_seed,
                0.0,
                INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
                1.0,
            ));
            material_cache.pulsar_beams.push(material.clone());
            commands.spawn((
                Name::new(format!(
                    "interstellar pulsar beams for {}",
                    component.body_id
                )),
                InterstellarPulsarBeam {
                    profile: interstellar_beam_profile,
                    profile_seed: central_input.profile_seed,
                    material: material.clone(),
                },
                Mesh3d(assets.sphere_meshes.pulsar_beam_topology.clone()),
                MeshMaterial3d(material),
                RenderLayers::layer(INTERSTELLAR_RENDER_LAYER),
                Transform::default(),
                Visibility::Visible,
                NoFrustumCulling,
                ChildOf(entity),
            ));
        }
        if body.kind != BodyKind::NeutronStar
            && let Some(profile) = AccretionDiskVisualProfile::from_central_object(central_input)
        {
            let disk_rotation = central_input.accretion_disk.map_or(Quat::IDENTITY, |disk| {
                let pole = Vec3::new(
                    disk.pole_system[0] as f32,
                    disk.pole_system[1] as f32,
                    disk.pole_system[2] as f32,
                )
                .normalize_or_zero();
                Quat::from_rotation_arc(Vec3::Z, pole)
            });
            let disk = spawn_accretion_disk_proxy(
                commands,
                assets.sphere_meshes.accretion_disk_topology.clone(),
                assets.accretion_disks,
                component.body_id,
                profile,
            );
            material_cache.accretion_disks.push(disk.material.clone());
            commands.entity(disk.proxy_entity).insert((
                InterstellarAccretionDisk {
                    profile: disk.profile,
                    material: disk.material.clone(),
                },
                RenderLayers::layer(INTERSTELLAR_RENDER_LAYER),
                Transform {
                    rotation: disk_rotation,
                    scale: Vec3::splat(INTERSTELLAR_DISK_EXTENT_IN_BODY_RADII),
                    ..default()
                },
                ChildOf(entity),
            ));
        }
    }
    true
}
