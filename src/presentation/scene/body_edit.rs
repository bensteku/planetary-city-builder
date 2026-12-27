use super::{
    appearance::solar_luminous_power_lm,
    habitability_invalidation::schedule_body_edit_rebuild,
    physical_record_edits::{
        FrameChild, child_mass, child_orbit_is_override, frame_pair_children, set_child_orbit,
        split_barycentric_pair, validate_physical_records, write_back_physical_records,
    },
    state::PresentationState,
};
use crate::presentation::actions::GameAction;
use crate::universe::{
    BodyKind, BodyRecord, GeneratedSystemMetadata, HabitabilityScreenRuntime, OrbitalFrameRecord,
};
use bevy::prelude::*;

pub(in crate::presentation::scene) fn apply_body_edit(
    action: GameAction,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
    metadata: &GeneratedSystemMetadata,
    habitability_screen: &mut HabitabilityScreenRuntime,
) -> Result<(), String> {
    action.validate()?;
    let body_id = match action {
        GameAction::SetBodyMass { body_id, .. }
        | GameAction::SetBodyRadius { body_id, .. }
        | GameAction::SetStarLuminosity { body_id, .. }
        | GameAction::SetBodySpin { body_id, .. }
        | GameAction::SetBodyOrbit { body_id, .. } => body_id,
        _ => return Err("action is not a physical body edit".to_owned()),
    };
    if !presentation
        .bodies
        .iter()
        .any(|body| body.body_id == body_id)
    {
        return Err(format!(
            "body {body_id} does not exist in the current scene"
        ));
    }
    let mut body_values: Vec<_> = body_records.iter().cloned().collect();
    body_values.sort_by_key(|body| body.id);
    let body_index = body_values
        .iter()
        .position(|body| body.id == body_id)
        .ok_or_else(|| format!("body {body_id} does not exist in the current system"))?;
    let mut frame_values: Vec<_> = frame_records.iter().copied().collect();
    frame_values.sort_by_key(|frame| frame.id);

    match action {
        GameAction::SetBodyMass { mass_kg, .. } => {
            let body = &mut body_values[body_index];
            let mass_log_ratio = mass_kg.ln() - body.mass_kg.ln();
            body.mass_kg = mass_kg;
            body.mass_is_override = true;
            if body.kind == BodyKind::BlackHole {
                body.radius_m = crate::universe::black_hole_event_horizon_radius_m(mass_kg);
                body.radius_is_override = false;
            } else if body.kind == BodyKind::Star {
                if !body.radius_is_override {
                    body.radius_m *= (0.8 * mass_log_ratio).exp();
                }
                if !body.luminosity_is_override {
                    body.luminosity_w = body
                        .luminosity_w
                        .map(|luminosity| luminosity * (3.5 * mass_log_ratio).exp());
                }
            }
            if !body.surface_gravity_m_s2().is_finite() || body.surface_gravity_m_s2() <= 0.0 {
                return Err("mass edit would make surface gravity non-finite".to_owned());
            }

            for frame_index in (0..frame_values.len()).rev() {
                let frame_id = frame_values[frame_index].id;
                let children = frame_pair_children(frame_id, &body_values, &frame_values);
                if children.is_empty() {
                    continue;
                }
                let new_total = children
                    .iter()
                    .map(|child| match *child {
                        FrameChild::Body(index) => body_values[index].mass_kg,
                        FrameChild::Frame(index) => frame_values[index].mass_kg,
                    })
                    .sum::<f64>();
                if !new_total.is_finite() || new_total <= 0.0 {
                    return Err(format!(
                        "mass edit would invalidate orbital frame {frame_id}"
                    ));
                }
                frame_values[frame_index].mass_kg = new_total;

                if children.len() == 2 {
                    let first = children[0];
                    let second = children[1];
                    let first_override =
                        child_orbit_is_override(first, &body_values, &frame_values);
                    let second_override =
                        child_orbit_is_override(second, &body_values, &frame_values);
                    if let Some(relative_orbit) = frame_values[frame_index].relative_orbit {
                        let first_new_mass = child_mass(first, &body_values, &frame_values);
                        let second_new_mass = child_mass(second, &body_values, &frame_values);
                        let (first_updated, second_updated) = split_barycentric_pair(
                            relative_orbit,
                            first_new_mass,
                            second_new_mass,
                        )?;
                        if !first_override {
                            set_child_orbit(
                                first,
                                first_updated,
                                &mut body_values,
                                &mut frame_values,
                            );
                        }
                        if !second_override {
                            set_child_orbit(
                                second,
                                second_updated,
                                &mut body_values,
                                &mut frame_values,
                            );
                        }
                    }
                }
            }
        }
        GameAction::SetBodyRadius { radius_m, .. } => {
            let body = &mut body_values[body_index];
            if body.kind == BodyKind::BlackHole {
                return Err("a black-hole event-horizon radius is derived from its mass".to_owned());
            }
            body.radius_m = radius_m;
            body.radius_is_override = true;
            if !body.surface_gravity_m_s2().is_finite() || body.surface_gravity_m_s2() <= 0.0 {
                return Err("radius edit would make surface gravity non-finite".to_owned());
            }
        }
        GameAction::SetStarLuminosity { luminosity_w, .. } => {
            let body = &mut body_values[body_index];
            if body.kind != BodyKind::Star {
                return Err(format!("body {body_id} is not a star"));
            }
            if !solar_luminous_power_lm(luminosity_w).is_finite() {
                return Err("luminosity is outside the renderer's finite range".to_owned());
            }
            body.luminosity_w = Some(luminosity_w);
            body.luminosity_is_override = true;
        }
        GameAction::SetBodySpin { spin, .. } => {
            if body_values[body_index].kind == BodyKind::BlackHole
                && spin.angular_speed_rad_s != 0.0
            {
                return Err("black-hole rotation is outside the current physical model".to_owned());
            }
            body_values[body_index].spin = spin;
            body_values[body_index].spin_is_override = true;
        }
        GameAction::SetBodyOrbit { orbit, .. } => {
            if body_values[body_index].orbit.is_none() {
                return Err(format!("body {body_id} has no orbit to edit"));
            }
            body_values[body_index].orbit = Some(orbit);
            body_values[body_index].orbit_is_override = true;
        }
        GameAction::SetFrameOrbit { .. }
        | GameAction::SetFramePairOrbit { .. }
        | GameAction::RegenerateSystem { .. } => {
            return Err("action is not a body property edit".to_owned());
        }
        _ => return Err("action is not a physical body edit".to_owned()),
    }

    validate_physical_records(&body_values, &frame_values)?;
    schedule_body_edit_rebuild(
        action,
        body_values[body_index].kind,
        &body_values,
        &frame_values,
        metadata,
        habitability_screen,
    );
    write_back_physical_records(
        body_values,
        frame_values,
        body_records,
        frame_records,
        presentation,
    );
    Ok(())
}
