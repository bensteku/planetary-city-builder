#[cfg(feature = "dev-control")]
use std::time::Instant;

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

use super::super::appearance::{
    AccretionDiskMaterial, PulsarBeamMaterial, SolarMappedMaterial, StarAtmosphereMaterial,
    StarSurfaceMaterial,
};
use super::super::appearance::{
    SystemCenterMarkerComponent, SystemCenterMarkerComposition, central_object_marker_inputs,
    compose_system_center_marker,
};
use super::super::interstellar_placement::{
    InterstellarDisplayPosition, SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
    map_system_localization, marker_radius_display_units,
};
use super::super::state::SharedSphereMeshes;
use super::{
    InterstellarViewState,
    marker_render::{MarkerRenderAssets, spawn_central_object_marker},
};
use crate::universe::{BodyId, GlobalSystemRecord, GlobalUniverse, SystemId};

#[cfg(test)]
mod tests;

const MAX_COMPOSED_MARKER_CENTERS: usize = 3;
#[derive(Resource, Default)]
pub(in crate::presentation::scene) struct InterstellarMarkerMaterialCache {
    pub(in crate::presentation::scene) solar_mapped: Vec<Handle<SolarMappedMaterial>>,
    pub(in crate::presentation::scene) star_surface: Vec<Handle<StarSurfaceMaterial>>,
    pub(in crate::presentation::scene) star_atmosphere: Vec<Handle<StarAtmosphereMaterial>>,
    pub(in crate::presentation::scene) pulsar_beams: Vec<Handle<PulsarBeamMaterial>>,
    pub(in crate::presentation::scene) accretion_disks: Vec<Handle<AccretionDiskMaterial>>,
}

impl InterstellarMarkerMaterialCache {
    #[cfg(feature = "dev-control")]
    fn material_count(&self) -> usize {
        self.solar_mapped.len()
            + self.star_surface.len()
            + self.star_atmosphere.len()
            + self.pulsar_beams.len()
            + self.accretion_disks.len()
    }
}

#[derive(Component)]
pub(in crate::presentation) struct SystemMarker {
    pub(in crate::presentation::scene) system_id: SystemId,
    pub(in crate::presentation::scene) body_id: BodyId,
    pub(in crate::presentation::scene) base_transform: Transform,
    pub(in crate::presentation::scene) base_scale: f32,
}

pub(in crate::presentation) struct SystemMarkerDerivation {
    pub(in crate::presentation) system_id: SystemId,
    pub(in crate::presentation) position_du: DVec3,
    pub(in crate::presentation) rotation: crate::starfield::StarfieldRotation,
    pub(in crate::presentation) composition: SystemCenterMarkerComposition,
}

impl SystemMarkerDerivation {
    pub(in crate::presentation::scene) fn center_body_ids(
        &self,
    ) -> impl Iterator<Item = BodyId> + '_ {
        composition_components(&self.composition)
            .iter()
            .map(|component| component.body_id)
    }
}

pub(in crate::presentation::scene) fn synchronize_marker_catalog(
    mut commands: Commands,
    global_universe: Option<Res<GlobalUniverse>>,
    sphere_meshes: Res<SharedSphereMeshes>,
    mut solar_mapped_materials: ResMut<Assets<SolarMappedMaterial>>,
    mut star_surface_materials: ResMut<Assets<StarSurfaceMaterial>>,
    mut star_atmosphere_materials: ResMut<Assets<StarAtmosphereMaterial>>,
    mut pulsar_beam_materials: ResMut<Assets<PulsarBeamMaterial>>,
    mut accretion_disk_materials: ResMut<Assets<AccretionDiskMaterial>>,
    mut material_cache: ResMut<InterstellarMarkerMaterialCache>,
    mut view_state: ResMut<InterstellarViewState>,
    mut existing_markers: Query<(Entity, &mut Visibility), With<SystemMarker>>,
) {
    let Some(global_universe) = global_universe else {
        return;
    };
    let interstellar_visible =
        view_state.is_interstellar() || view_state.source_blend_progress().is_some();
    if view_state.catalog_initialized && !global_universe.is_changed() {
        for (_, mut visibility) in &mut existing_markers {
            *visibility = if interstellar_visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
        return;
    }
    for (entity, _) in &existing_markers {
        commands.entity(entity).despawn();
    }
    clear_marker_materials(
        &mut material_cache,
        &mut solar_mapped_materials,
        &mut star_surface_materials,
        &mut star_atmosphere_materials,
        &mut pulsar_beam_materials,
        &mut accretion_disk_materials,
    );

    #[cfg(feature = "dev-control")]
    let prepare_started = Instant::now();
    let prepared = prepare_system_markers(&global_universe);
    #[cfg(feature = "dev-control")]
    let catalog_prepare_ms = prepare_started.elapsed().as_secs_f64() * 1_000.0;
    #[cfg(feature = "dev-control")]
    let proxy_command_build_started = Instant::now();
    view_state.handle_marker_catalog_rebuild(&prepared);
    view_state.marker_records = prepared;
    view_state.reset_camera();
    let (center_du, extent_du) = catalog_bounds(&view_state.marker_records);
    view_state.catalog_center_du = center_du;
    view_state.catalog_initialized = true;
    view_state.extent_du = extent_du;
    let view_origin = InterstellarDisplayPosition::from_display_units(center_du)
        .unwrap_or(InterstellarDisplayPosition::STARFIELD_ORIGIN);

    #[cfg(feature = "dev-control")]
    let mut marker_proxy_count = 0;
    let mut render_assets = MarkerRenderAssets {
        sphere_meshes: &sphere_meshes,
        solar_mapped: &mut solar_mapped_materials,
        star_surface: &mut star_surface_materials,
        star_atmosphere: &mut star_atmosphere_materials,
        pulsar_beams: &mut pulsar_beam_materials,
        accretion_disks: &mut accretion_disk_materials,
    };
    for system_marker in &view_state.marker_records {
        let Some(record) = global_universe.system(system_marker.system_id) else {
            continue;
        };
        let system_rotation = DQuat::from_xyzw(
            system_marker.rotation.x,
            system_marker.rotation.y,
            system_marker.rotation.z,
            system_marker.rotation.w,
        )
        .normalize();
        for component in composition_components(&system_marker.composition) {
            let Some(radius_du) =
                marker_radius_display_units(component.radius_fraction_of_envelope)
            else {
                continue;
            };
            let component_offset_du = DVec3::new(
                f64::from(component.offset_in_envelope_radii[0])
                    * SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
                f64::from(component.offset_in_envelope_radii[1])
                    * SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
                0.0,
            );
            let component_position_du =
                system_marker.position_du + system_rotation * component_offset_du;
            let Some(relative_position_du) =
                InterstellarDisplayPosition::from_display_units(component_position_du)
                    .and_then(|position| position.relative_to(view_origin))
            else {
                continue;
            };
            let component_rotation = Quat::from_xyzw(
                system_rotation.x as f32,
                system_rotation.y as f32,
                system_rotation.z as f32,
                system_rotation.w as f32,
            );
            if spawn_central_object_marker(
                &mut commands,
                record,
                system_marker,
                component,
                relative_position_du.as_vec3(),
                component_rotation,
                radius_du as f32,
                interstellar_visible,
                &mut render_assets,
                &mut material_cache,
            ) {
                #[cfg(feature = "dev-control")]
                {
                    marker_proxy_count += 1;
                }
            }
        }
    }
    #[cfg(feature = "dev-control")]
    view_state.record_catalog_performance(
        catalog_prepare_ms,
        proxy_command_build_started.elapsed().as_secs_f64() * 1_000.0,
        marker_proxy_count,
        material_cache.material_count(),
    );
}

fn clear_marker_materials(
    cache: &mut InterstellarMarkerMaterialCache,
    solar_mapped: &mut Assets<SolarMappedMaterial>,
    star_surface: &mut Assets<StarSurfaceMaterial>,
    star_atmosphere: &mut Assets<StarAtmosphereMaterial>,
    pulsar_beams: &mut Assets<PulsarBeamMaterial>,
    accretion_disks: &mut Assets<AccretionDiskMaterial>,
) {
    for handle in cache.solar_mapped.drain(..) {
        solar_mapped.remove(handle.id());
    }
    for handle in cache.star_surface.drain(..) {
        star_surface.remove(handle.id());
    }
    for handle in cache.star_atmosphere.drain(..) {
        star_atmosphere.remove(handle.id());
    }
    for handle in cache.pulsar_beams.drain(..) {
        pulsar_beams.remove(handle.id());
    }
    for handle in cache.accretion_disks.drain(..) {
        accretion_disks.remove(handle.id());
    }
}

fn prepare_system_markers(universe: &GlobalUniverse) -> Vec<SystemMarkerDerivation> {
    universe
        .systems()
        .filter_map(|record| prepare_system_marker(record))
        .collect()
}

fn prepare_system_marker(record: &GlobalSystemRecord) -> Option<SystemMarkerDerivation> {
    let placement = map_system_localization(record.localization())?;
    let position_du = placement
        .position
        .relative_to(InterstellarDisplayPosition::STARFIELD_ORIGIN)?;
    let composition = compose_system_center_marker(
        central_object_marker_inputs(record),
        MAX_COMPOSED_MARKER_CENTERS,
    )?;
    Some(SystemMarkerDerivation {
        system_id: record.system().id,
        position_du,
        rotation: placement.system_to_starfield_rotation,
        composition,
    })
}

fn composition_components(
    composition: &SystemCenterMarkerComposition,
) -> &[SystemCenterMarkerComponent] {
    match composition {
        SystemCenterMarkerComposition::Single(component)
        | SystemCenterMarkerComposition::DominantRepresentative(component) => {
            std::slice::from_ref(component)
        }
        SystemCenterMarkerComposition::Compressed(components) => components,
    }
}

fn catalog_bounds(prepared: &[SystemMarkerDerivation]) -> (DVec3, f64) {
    if prepared.is_empty() {
        return (DVec3::ZERO, 1.0);
    }

    let center = prepared
        .iter()
        .map(|system| system.position_du)
        .sum::<DVec3>()
        / prepared.len() as f64;
    let extent = prepared
        .iter()
        .map(|system| (system.position_du - center).length())
        .fold(0.0, f64::max);
    (center, extent)
}
