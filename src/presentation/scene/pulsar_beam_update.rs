use super::{
    appearance::{
        NeutronStarPulsarProfile, PulsarBeamMaterial, central_object_presentation_input,
        update_pulsar_beam_material,
    },
    interstellar_view::{
        INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE, INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
        INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE, InterstellarViewState,
        system_display_units_per_interstellar_du,
    },
    state::{PresentationState, PulsarBeamProxy},
    transition_blend::{SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS, smoothstep01},
};
use crate::universe::{BodyRecord, GeneratedSystemMetadata, SandboxClock};
use bevy::prelude::*;

/// Dimensionless easing power that keeps beam dimensions smaller longer during the handoff.
const PULSAR_BEAM_SIZE_TRANSITION_EASE_POWER: f32 = 1.2;

pub(super) fn update_pulsar_beams(
    clock: Res<SandboxClock>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    mut materials: ResMut<Assets<PulsarBeamMaterial>>,
    body_records: Query<&BodyRecord>,
    mut beam_proxies: Query<(&PulsarBeamProxy, &mut Transform, &mut Visibility)>,
) {
    let elapsed_seconds = clock.elapsed_seconds();
    if view_state.is_interstellar() {
        for body_link in &presentation.bodies {
            if let Some(beam) = &body_link.pulsar_beam
                && let Ok((_, _, mut visibility)) = beam_proxies.get_mut(beam.proxy_entity)
            {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    }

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
        let transition_progress = view_state.transition_reveal_progress();
        // Keep the system beam at marker scale until the interstellar marker has faded out.
        let blend = transition_progress.map_or(1.0, |progress| {
            smoothstep01(
                (progress - SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS)
                    / (1.0 - SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS),
            )
        });
        let size_blend = blend.powf(PULSAR_BEAM_SIZE_TRANSITION_EASE_POWER);
        let marker_radius = view_state
            .locked_marker_component_radius(body_link.body_id)
            .zip(system_display_units_per_interstellar_du(&presentation))
            .map(|(marker_radius_interstellar_du, display_unit_scale)| {
                marker_radius_interstellar_du * display_unit_scale
            });
        let (beam_profile, beam_elapsed_seconds, beam_length_display_units, beam_radius) =
            if let Some(marker_radius) = marker_radius {
                let interstellar_visibility = transition_progress.map_or(1.0, |progress| {
                    smoothstep01(progress / SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS)
                });
                let beam_profile = NeutronStarPulsarProfile {
                    beam_max_phase_delay_periods: profile.beam_max_phase_delay_periods
                        * (INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE
                            + (1.0 - INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE)
                                * f64::from(blend)),
                    beam_irregularity_fraction: profile.beam_irregularity_fraction
                        * (INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE
                            + (1.0 - INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE) * blend),
                    beam_visibility_strength: profile.beam_visibility_strength
                        * interstellar_visibility,
                    ..profile
                };
                let interstellar_length =
                    marker_radius * INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII;
                let system_length = profile
                    .beam_length_display_units(presentation.system_pan_radius, display_radius);
                let blended_length =
                    interstellar_length + (system_length - interstellar_length) * size_blend;
                let blended_radius = marker_radius + (display_radius - marker_radius) * size_blend;
                // Keep beam phase aligned with the neutron-star surface on the global simulation clock.
                (
                    beam_profile,
                    elapsed_seconds,
                    blended_length,
                    blended_radius,
                )
            } else {
                (
                    profile,
                    elapsed_seconds,
                    profile
                        .beam_length_display_units(presentation.system_pan_radius, display_radius),
                    display_radius,
                )
            };
        let orientation = profile.presentation_orientation_at_elapsed_seconds(beam_elapsed_seconds);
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
        update_pulsar_beam_material(
            &mut materials,
            &beam.material,
            beam_profile,
            input.profile_seed,
            beam_elapsed_seconds,
            beam_length_display_units,
            beam_radius,
        );
    }
}
