use super::{
    appearance::{AccretionDiskMaterial, update_accretion_disk_material},
    interstellar_view::InterstellarViewState,
    state::{AccretionDiskProxy, PresentationState, SystemCamera},
};
use crate::universe::{BodyRecord, SandboxClock};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

pub(super) fn update_accretion_disks(
    clock: Res<SandboxClock>,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    system_camera: Single<&Transform, (With<SystemCamera>, Without<AccretionDiskProxy>)>,
    mut materials: ResMut<Assets<AccretionDiskMaterial>>,
    body_records: Query<&BodyRecord>,
    mut disk_proxies: Query<(&AccretionDiskProxy, &mut Transform, &mut Visibility)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    let camera_position = system_camera.translation;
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
        let Some(disk_state) = body.accretion_disk else {
            continue;
        };
        let full_outer_radius = disk.outer_radius_display_units;
        let outer_radius = view_state.accretion_disk_transition_outer_radius(
            body_link.body_id,
            full_outer_radius,
            &presentation,
        );
        if !outer_radius.is_finite() || outer_radius <= 0.0 {
            continue;
        }
        let pole = DVec3::from_array(disk_state.pole_system);
        if !pole.is_finite() || pole.length_squared() <= f64::EPSILON {
            continue;
        }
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
        let camera_local = rotation.inverse() * (camera_position - display_position) / volume_scale;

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
