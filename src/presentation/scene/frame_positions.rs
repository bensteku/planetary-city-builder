use super::state::PresentationState;
use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, OrbitalFrameRecord, OrbitalPosition, SandboxClock};
use bevy::math::DVec3;
use bevy::prelude::*;

pub(super) fn update_frame_positions(
    clock: &SandboxClock,
    display_scale: &DisplayScale,
    context_spacing_scale: f32,
    presentation: &mut PresentationState,
    frame_records: &Query<&OrbitalFrameRecord>,
) {
    for index in 0..presentation.frames.len() {
        let frame_link = presentation.frames[index].clone();
        let parent_system_display = frame_link
            .parent_frame_index
            .and_then(|parent| {
                presentation
                    .frame_system_display_positions
                    .get(parent)
                    .copied()
            })
            .unwrap_or(DVec3::ZERO);
        let parent_physical = frame_link
            .parent_frame_index
            .and_then(|parent| presentation.frame_physical_positions_m.get(parent).copied())
            .unwrap_or(DVec3::ZERO);
        let Ok(frame) = frame_records.get(frame_link.domain_entity) else {
            push_frame_position(presentation, parent_system_display, parent_physical);
            presentation.frame_orbit_bounds.push(0.0);
            continue;
        };

        let (system_display_position, physical_position) =
            if let (Some(parent_index), Some(orbit)) = (frame_link.parent_frame_index, frame.orbit)
            {
                let parent_frame = &presentation.frames[parent_index];
                let Ok(parent_record) = frame_records.get(parent_frame.domain_entity) else {
                    push_frame_position(presentation, parent_system_display, parent_physical);
                    presentation.frame_orbit_bounds.push(0.0);
                    continue;
                };
                match orbit.position_at_seconds_with_total_mass(
                    parent_record.mass_kg,
                    clock.elapsed_seconds(),
                ) {
                    Ok(local_position_m) => {
                        let mapped_offset = display_scale.map_orbital_offset_blended(
                            local_position_m,
                            BodyKind::RockyPlanet,
                            0.0,
                            0.0,
                            display_scale.blend(),
                        ) * context_spacing_scale
                            * frame_link.orbit_clearance_scale;
                        (
                            parent_system_display + mapped_offset.as_dvec3(),
                            parent_physical + orbital_offset_dvec3(local_position_m),
                        )
                    }
                    Err(error) => {
                        error!("could not evaluate orbital frame {}: {error}", frame.id);
                        (parent_system_display, parent_physical)
                    }
                }
            } else {
                (DVec3::ZERO, DVec3::ZERO)
            };

        let parent_bound = frame_link
            .parent_frame_index
            .and_then(|parent| presentation.frame_orbit_bounds.get(parent).copied())
            .unwrap_or(0.0);
        let local_bound = frame.orbit.map_or(0.0, |orbit| {
            let apoapsis = OrbitalPosition {
                x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
                y_m: 0.0,
                z_m: 0.0,
            };
            display_scale
                .map_orbital_offset_blended(
                    apoapsis,
                    BodyKind::RockyPlanet,
                    0.0,
                    0.0,
                    display_scale.blend(),
                )
                .length()
                * context_spacing_scale
                * frame_link.orbit_clearance_scale
        });
        push_frame_position(presentation, system_display_position, physical_position);
        presentation
            .frame_orbit_bounds
            .push(parent_bound + local_bound);
    }
}

fn push_frame_position(
    presentation: &mut PresentationState,
    system_display_position: DVec3,
    physical_position_m: DVec3,
) {
    presentation
        .frame_system_display_positions
        .push(system_display_position);
    presentation
        .frame_physical_positions_m
        .push(physical_position_m);
}

fn orbital_offset_dvec3(position: OrbitalPosition) -> DVec3 {
    DVec3::new(position.x_m, position.y_m, position.z_m)
}
