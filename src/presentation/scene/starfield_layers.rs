use super::{andromeda, milky_way, nebulae, other_galaxies, starfield_view::StarfieldViewConfig};
use bevy::prelude::*;

pub(super) fn spawn_starfield_layers(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    camera_entity: Entity,
    camera_transform: Transform,
    starfield_view: &StarfieldViewConfig,
) {
    let (view_input, milky_way_intensity_scale) =
        starfield_view.milky_way_layer_input(starfield_view.view_input());
    milky_way::spawn_milky_way_layer(
        commands,
        meshes,
        materials,
        camera_entity,
        camera_transform,
        view_input,
        milky_way_intensity_scale,
        starfield_view.dust_cloud_masks(),
    );
    andromeda::spawn_andromeda_layer(commands, meshes, materials, camera_entity);
    other_galaxies::spawn_other_galaxy_layers(commands, meshes, materials, camera_entity);
    nebulae::spawn_nebula_layers(commands, meshes, materials, camera_entity);
}
