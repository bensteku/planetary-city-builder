use super::{
    appearance::{
        CentralObjectPresentationInput, NeutronStarPulsarProfile, SolarMappedLighting,
        SolarMappedMaterial, SolarMappedUniform, StarAtmosphereMaterial, StarPresentationInput,
        StarSurfaceMaterial, body_material_for_kind, central_object_presentation_input,
        neutron_star_surface_material, star_atmosphere_material, star_chromosphere_material,
        star_filament_material, star_large_scale_corona_material, star_presentation_input,
        star_surface_material, white_dwarf_star_surface_material,
    },
    geometry::{
        STAR_FILAMENT_COUNT, STAR_JET_COUNT, STAR_PROMINENCE_LOOP_COUNT, STAR_STREAMER_FAN_COUNT,
    },
    state::{SharedSphereMeshes, StarAtmospherePresentation},
};
use crate::universe::{BodyKind, BodyRecord, SOLAR_LUMINOSITY_W};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

pub(in crate::presentation::scene) struct CentralObjectSurfaceMaterials {
    pub(in crate::presentation::scene) standard: Option<Handle<SolarMappedMaterial>>,
    pub(in crate::presentation::scene) star: Option<Handle<StarSurfaceMaterial>>,
    pub(in crate::presentation::scene) star_input: Option<StarPresentationInput>,
    pub(in crate::presentation::scene) central_input: Option<CentralObjectPresentationInput>,
    pub(in crate::presentation::scene) pulsar_profile: Option<NeutronStarPulsarProfile>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::presentation::scene) fn central_object_surface_materials(
    system_seed: u64,
    body: &BodyRecord,
    appearance: super::appearance::SurfaceAppearance,
    maximum_planetary_inclination_rad: f64,
    standard_materials: &mut Assets<SolarMappedMaterial>,
    star_materials: &mut Assets<StarSurfaceMaterial>,
) -> CentralObjectSurfaceMaterials {
    let star_input = star_presentation_input(system_seed, body);
    let central_input = central_object_presentation_input(system_seed, body);
    let pulsar_profile = (body.kind == BodyKind::NeutronStar)
        .then_some(central_input)
        .flatten()
        .map(|input| {
            NeutronStarPulsarProfile::from_seed(
                input.profile_seed,
                maximum_planetary_inclination_rad,
            )
        });
    let star = star_input
        .map(star_surface_material)
        .or_else(|| {
            (body.kind == BodyKind::WhiteDwarf)
                .then_some(central_input)
                .flatten()
                .map(white_dwarf_star_surface_material)
        })
        .or_else(|| {
            central_input
                .zip(pulsar_profile)
                .map(|(input, profile)| neutron_star_surface_material(input, profile))
        })
        .map(|material| star_materials.add(material));
    let standard = star.is_none().then(|| {
        standard_materials.add(SolarMappedMaterial {
            base: body_material_for_kind(body.kind, appearance),
            extension: SolarMappedLighting {
                params: SolarMappedUniform::from_appearance(appearance),
            },
        })
    });

    CentralObjectSurfaceMaterials {
        standard,
        star,
        star_input,
        central_input,
        pulsar_profile,
    }
}

pub(in crate::presentation::scene) fn central_system_luminosity_w<'a>(
    bodies: impl IntoIterator<Item = &'a BodyRecord>,
) -> f64 {
    bodies
        .into_iter()
        .filter(|body| body.kind.is_system_center())
        .filter_map(|body| {
            if body.kind == BodyKind::Star {
                Some(body.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W))
            } else {
                body.emitted_luminosity_w()
            }
        })
        .sum()
}

pub(in crate::presentation::scene) fn spawn_star_atmosphere(
    commands: &mut Commands,
    parent: Entity,
    body_id: crate::universe::BodyId,
    sphere_meshes: &SharedSphereMeshes,
    input: StarPresentationInput,
    materials: &mut Assets<StarAtmosphereMaterial>,
    render_layers: RenderLayers,
) -> StarAtmospherePresentation {
    let strand_material = materials.add(star_atmosphere_material(input));
    let chromosphere_material = materials.add(star_chromosphere_material(input));
    let filament_material = materials.add(star_filament_material(input));
    let corona_material = materials.add(star_large_scale_corona_material(input));
    let chromosphere_mesh = sphere_meshes
        .levels
        .last()
        .cloned()
        .expect("sphere LOD meshes are nonempty");
    for (name, mesh, material) in [
        (
            format!("chromosphere proxy for {body_id}"),
            chromosphere_mesh,
            chromosphere_material.clone(),
        ),
        (
            format!("stellar atmosphere strands for {body_id}"),
            sphere_meshes.atmosphere_strand_topology.clone(),
            strand_material.clone(),
        ),
        (
            format!("stellar filaments for {body_id}"),
            sphere_meshes.atmosphere_filament_topology.clone(),
            filament_material.clone(),
        ),
        (
            format!("large-scale corona for {body_id}"),
            sphere_meshes.atmosphere_streamer_topology.clone(),
            corona_material.clone(),
        ),
    ] {
        commands.spawn((
            Name::new(name),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            render_layers.clone(),
            Transform::default(),
            ChildOf(parent),
        ));
    }

    StarAtmospherePresentation {
        strand_material,
        chromosphere_material,
        filament_material,
        corona_material,
        prominence_loop_count: STAR_PROMINENCE_LOOP_COUNT,
        jet_strand_count: STAR_JET_COUNT,
        filament_strand_count: STAR_FILAMENT_COUNT,
        streamer_fan_count: STAR_STREAMER_FAN_COUNT,
    }
}
