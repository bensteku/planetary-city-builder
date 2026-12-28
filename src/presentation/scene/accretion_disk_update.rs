use super::{
    appearance::{AccretionDiskMaterial, update_accretion_disk_material},
    state::{AccretionDiskProxy, PresentationState},
};
use crate::universe::{BodyRecord, SandboxClock};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

pub(super) fn update_accretion_disks(
    clock: Res<SandboxClock>,
    presentation: Res<PresentationState>,
    mut materials: ResMut<Assets<AccretionDiskMaterial>>,
    body_records: Query<&BodyRecord>,
    mut disk_proxies: Query<(&AccretionDiskProxy, &mut Transform, &mut Visibility)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    for (index, body_link) in presentation.bodies.iter().enumerate() {
        let Some(disk) = body_link.accretion_disk.as_ref() else {
            continue;
        };
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(display_position) = presentation.display_positions.get(index).copied() else {
            continue;
        };
        let Some(source_radius) = presentation.display_radii.get(index).copied() else {
            continue;
        };
        let pole = DVec3::from_array(body.spin.pole_system);
        if !pole.is_finite() || pole.length_squared() <= f64::EPSILON {
            continue;
        }

        let outer_radius = disk
            .profile
            .outer_radius_display_units(presentation.system_pan_radius, source_radius);
        let orientation = DQuat::from_rotation_arc(DVec3::Z, pole.normalize());
        let rotation = Quat::from_xyzw(
            orientation.x as f32,
            orientation.y as f32,
            orientation.z as f32,
            orientation.w as f32,
        );
        // The proxy cube spans [-1, 1] on each axis. Black-hole lensing needs extra vertical
        // raster coverage for rays that sample the far side of the disk above and below its plane.
        let volume_scale = Vec3::new(
            outer_radius,
            outer_radius,
            outer_radius * disk.profile.lensing_proxy_half_height_fraction,
        );
        let camera_local = rotation.inverse()
            * (presentation.render_frame.camera_local_transform.translation - display_position)
            / volume_scale;

        if let Ok((proxy, mut transform, mut visibility)) = disk_proxies.get_mut(disk.proxy_entity)
        {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            transform.translation = display_position;
            transform.rotation = rotation;
            transform.scale = volume_scale;
            *visibility = Visibility::Visible;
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
