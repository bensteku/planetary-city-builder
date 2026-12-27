use bevy::prelude::World;
use serde_json::{Value, json};

use crate::presentation::scene::PresentationState;
use crate::universe::OrbitalFrameRecord;

use super::coordinates::system_display_position;

pub(super) fn frames_json(world: &World, presentation: &PresentationState) -> Vec<Value> {
    presentation
        .frames
        .iter()
        .enumerate()
        .filter_map(|(index, frame)| {
            let record = world.get::<OrbitalFrameRecord>(frame.domain_entity)?;
            let physical_position_m = presentation.frame_physical_positions_m.get(index).copied();
            let render_local_position = presentation.frame_display_positions.get(index).copied();
            let system_display_position = system_display_position(
                presentation
                    .frame_system_display_positions
                    .get(index)
                    .copied(),
            );
            Some(json!({
                "id": record.id,
                "parent_frame_id": record.parent_frame,
                "mass_kg": record.mass_kg,
                "relative_orbit": record.relative_orbit,
                "relative_orbit_is_override": record.relative_orbit_is_override,
                "orbit": record.orbit,
                "orbit_is_override": record.orbit_is_override,
                "display_position": system_display_position,
                "render_local_position": render_local_position.map(|position| position.to_array()),
                "physical_position_m": physical_position_m.map(|position| position.to_array()),
                "orbit_clearance_scale": frame.orbit_clearance_scale,
            }))
        })
        .collect()
}
