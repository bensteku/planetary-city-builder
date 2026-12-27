use super::{
    appearance::{
        PulsarBeamMaterial, central_object_presentation_input, update_pulsar_beam_material,
    },
    state::{PresentationState, PulsarBeamProxy},
};
use crate::universe::{BodyRecord, GeneratedSystemMetadata, SandboxClock};
use bevy::prelude::*;

pub(super) fn update_pulsar_beams(
    clock: Res<SandboxClock>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    mut materials: ResMut<Assets<PulsarBeamMaterial>>,
    body_records: Query<&BodyRecord>,
    mut beam_proxies: Query<(&PulsarBeamProxy, &mut Transform, &mut Visibility)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    for (index, body_link) in presentation.bodies.iter().enumerate() {
        let (Some(profile), Some(beam)) = (
            body_link.neutron_star_pulsar_profile,
            body_link.pulsar_beam.as_ref(),
        ) else {
            continue;
        };
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(input) = central_object_presentation_input(metadata.seed, body) else {
            continue;
        };
        let Some(display_position) = presentation.display_positions.get(index).copied() else {
            continue;
        };
        let Some(display_radius) = presentation.display_radii.get(index).copied() else {
            continue;
        };
        let orientation = profile.presentation_orientation_at_elapsed_seconds(elapsed_seconds);
        if let Ok((proxy, mut transform, mut visibility)) = beam_proxies.get_mut(beam.proxy_entity)
        {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            transform.translation = display_position;
            transform.rotation = Quat::from_xyzw(
                orientation.x as f32,
                orientation.y as f32,
                orientation.z as f32,
                orientation.w as f32,
            );
            transform.scale = Vec3::ONE;
            *visibility = Visibility::Visible;
        }
        let beam_length_display_units =
            profile.beam_length_display_units(presentation.system_pan_radius, display_radius);
        update_pulsar_beam_material(
            &mut materials,
            &beam.material,
            profile,
            input.profile_seed,
            elapsed_seconds,
            beam_length_display_units,
            display_radius,
        );
    }
}
