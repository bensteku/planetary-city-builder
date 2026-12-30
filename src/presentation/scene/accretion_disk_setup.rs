use super::appearance::{
    AccretionDiskMaterial, AccretionDiskVisualProfile, accretion_disk_material,
};
use super::state::{AccretionDiskPresentation, AccretionDiskProxy};
use crate::universe::BodyId;
use bevy::prelude::*;

pub(super) fn spawn_accretion_disk_proxy(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    materials: &mut Assets<AccretionDiskMaterial>,
    body_id: BodyId,
    profile: AccretionDiskVisualProfile,
) -> AccretionDiskPresentation {
    let material = materials.add(accretion_disk_material(profile, 0.0, Vec3::ZERO));
    let proxy_entity = commands
        .spawn((
            Name::new(format!("accretion disk for {body_id}")),
            AccretionDiskProxy { body_id },
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Visible,
        ))
        .id();
    AccretionDiskPresentation {
        proxy_entity,
        material,
        profile,
        outer_radius_display_units: 0.0,
    }
}
