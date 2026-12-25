use super::{
    habitability_invalidation::schedule_frame_edit_rebuild,
    physical_record_edits::{
        child_mass, frame_pair_children, set_child_orbit, split_barycentric_pair,
        validate_physical_records, write_back_physical_records,
    },
    state::PresentationState,
};
use crate::presentation::actions::GameAction;
use crate::universe::{
    BodyRecord, GeneratedSystemMetadata, HabitabilityScreenRuntime, OrbitalFrameRecord,
};
use bevy::prelude::*;

pub(in crate::presentation::scene) fn apply_frame_edit(
    action: GameAction,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
    metadata: &GeneratedSystemMetadata,
    habitability_screen: &mut HabitabilityScreenRuntime,
) -> Result<(), String> {
    action.validate()?;
    if let GameAction::SetFramePairOrbit { frame_id, orbit } = action {
        let mut body_values: Vec<_> = body_records.iter().cloned().collect();
        body_values.sort_by_key(|body| body.id);
        let mut frame_values: Vec<_> = frame_records.iter().copied().collect();
        frame_values.sort_by_key(|frame| frame.id);
        let frame_index = frame_values
            .iter()
            .position(|frame| frame.id == frame_id)
            .ok_or_else(|| {
                format!("orbital frame {frame_id} does not exist in the current system")
            })?;
        if frame_values[frame_index].relative_orbit.is_none() {
            return Err(format!(
                "orbital frame {frame_id} has no two-child pair orbit"
            ));
        }
        let children = frame_pair_children(frame_id, &body_values, &frame_values);
        if children.len() != 2 {
            return Err(format!(
                "orbital frame {frame_id} does not have exactly two pair members"
            ));
        }
        let first_mass = child_mass(children[0], &body_values, &frame_values);
        let second_mass = child_mass(children[1], &body_values, &frame_values);
        let (first_orbit, second_orbit) = split_barycentric_pair(orbit, first_mass, second_mass)?;
        set_child_orbit(
            children[0],
            first_orbit,
            &mut body_values,
            &mut frame_values,
        );
        set_child_orbit(
            children[1],
            second_orbit,
            &mut body_values,
            &mut frame_values,
        );
        frame_values[frame_index].relative_orbit = Some(orbit);
        frame_values[frame_index].relative_orbit_is_override = true;
        validate_physical_records(&body_values, &frame_values)?;
        schedule_frame_edit_rebuild(&body_values, &frame_values, metadata, habitability_screen);
        write_back_physical_records(
            body_values,
            frame_values,
            body_records,
            frame_records,
            presentation,
        );
        return Ok(());
    }
    if let GameAction::SetFrameOrbit { frame_id, orbit } = action {
        let mut body_values: Vec<_> = body_records.iter().cloned().collect();
        body_values.sort_by_key(|body| body.id);
        let mut frame_values: Vec<_> = frame_records.iter().copied().collect();
        frame_values.sort_by_key(|frame| frame.id);
        let frame_index = frame_values
            .iter()
            .position(|frame| frame.id == frame_id)
            .ok_or_else(|| {
                format!("orbital frame {frame_id} does not exist in the current system")
            })?;
        if frame_values[frame_index].parent_frame.is_none() {
            return Err(format!(
                "root orbital frame {frame_id} has no orbit to edit"
            ));
        }
        frame_values[frame_index].orbit = Some(orbit);
        frame_values[frame_index].orbit_is_override = true;
        validate_physical_records(&body_values, &frame_values)?;
        schedule_frame_edit_rebuild(&body_values, &frame_values, metadata, habitability_screen);
        for updated in frame_values {
            if let Some(link) = presentation
                .frames
                .iter()
                .find(|link| link.id == updated.id)
                && let Ok(mut frame) = frame_records.get_mut(link.domain_entity)
            {
                *frame = updated;
            }
        }
        return Ok(());
    }
    Err("action is not an orbital frame edit".to_owned())
}
