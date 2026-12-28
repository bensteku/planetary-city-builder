use super::state::PresentationState;
use crate::universe::{BodyKind, BodyRecord, OrbitElements, OrbitalFrameId, OrbitalFrameRecord};
use bevy::prelude::*;

#[derive(Clone, Copy)]
pub(in crate::presentation::scene) enum FrameChild {
    Body(usize),
    Frame(usize),
}

pub(in crate::presentation::scene) fn frame_pair_children(
    frame_id: OrbitalFrameId,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Vec<FrameChild> {
    let mut children = Vec::with_capacity(2);
    children.extend(
        frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame.parent_frame == Some(frame_id))
            .map(|(index, _)| FrameChild::Frame(index)),
    );
    children.extend(
        bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| body.kind.is_system_center() && body.parent_frame == Some(frame_id))
            .map(|(index, _)| FrameChild::Body(index)),
    );
    children
}

pub(in crate::presentation::scene) fn child_orbit_is_override(
    child: FrameChild,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> bool {
    match child {
        FrameChild::Body(index) => bodies[index].orbit_is_override,
        FrameChild::Frame(index) => frames[index].orbit_is_override,
    }
}

pub(in crate::presentation::scene) fn child_mass(
    child: FrameChild,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> f64 {
    match child {
        FrameChild::Body(index) => bodies[index].mass_kg,
        FrameChild::Frame(index) => frames[index].mass_kg,
    }
}

pub(in crate::presentation::scene) fn set_child_orbit(
    child: FrameChild,
    orbit: OrbitElements,
    bodies: &mut [BodyRecord],
    frames: &mut [OrbitalFrameRecord],
) {
    match child {
        FrameChild::Body(index) => {
            bodies[index].orbit = Some(orbit);
            bodies[index].orbit_is_override = false;
        }
        FrameChild::Frame(index) => {
            frames[index].orbit = Some(orbit);
            frames[index].orbit_is_override = false;
        }
    }
}

pub(in crate::presentation::scene) fn split_barycentric_pair(
    relative_orbit: OrbitElements,
    first_mass_kg: f64,
    second_mass_kg: f64,
) -> Result<(OrbitElements, OrbitElements), String> {
    let total_mass_kg = first_mass_kg + second_mass_kg;
    let mean_motion_rad_s = relative_orbit.mean_motion_for_total_mass(total_mass_kg);
    if !relative_orbit.is_valid()
        || !first_mass_kg.is_finite()
        || first_mass_kg <= 0.0
        || !second_mass_kg.is_finite()
        || second_mass_kg <= 0.0
        || !total_mass_kg.is_finite()
        || !mean_motion_rad_s.is_finite()
        || !(crate::universe::MIN_AUTHORED_ORBITAL_RATE_RAD_S
            ..=crate::universe::MAX_AUTHORED_ORBITAL_RATE_RAD_S)
            .contains(&mean_motion_rad_s)
    {
        return Err("pair orbit or member masses are invalid".to_owned());
    }
    let mut first = relative_orbit;
    first.semi_major_axis_m *= second_mass_kg / total_mass_kg;
    first.argument_of_periapsis_rad =
        (first.argument_of_periapsis_rad + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU);
    first.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    let mut second = relative_orbit;
    second.semi_major_axis_m *= first_mass_kg / total_mass_kg;
    second.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    if !first.is_valid() || !second.is_valid() {
        return Err("pair mass ratio produces an unsupported barycentric offset".to_owned());
    }
    Ok((first, second))
}

pub(in crate::presentation::scene) fn validate_physical_records(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<(), String> {
    for body in bodies {
        let accretion_model_valid =
            if matches!(body.kind, BodyKind::NeutronStar | BodyKind::BlackHole) {
                body.accretion_disk.is_none_or(|disk| disk.is_valid())
                    && (body.kind != BodyKind::BlackHole
                        || ((body.radius_m
                            - crate::universe::black_hole_event_horizon_radius_m(body.mass_kg))
                        .abs()
                            <= body.radius_m.abs().max(1.0) * 1.0e-12
                            && body.spin.angular_speed_rad_s == 0.0))
            } else {
                body.accretion_disk.is_none()
            };
        if !body.mass_kg.is_finite()
            || body.mass_kg <= 0.0
            || body.mass_kg > crate::universe::MAX_BODY_MASS_KG
            || !body.radius_m.is_finite()
            || !(crate::universe::MIN_BODY_RADIUS_M..=crate::universe::MAX_BODY_RADIUS_M)
                .contains(&body.radius_m)
            || !body.surface_gravity_m_s2().is_finite()
            || body.surface_gravity_m_s2() <= 0.0
            || body
                .luminosity_w
                .is_some_and(|value| !value.is_finite() || value <= 0.0)
            || !accretion_model_valid
            || !body.spin.is_valid()
            || body.orbit.is_some_and(|orbit| !orbit.is_valid())
        {
            return Err("edit would leave invalid or numerically unsafe body data".to_owned());
        }
    }

    for frame in frames {
        if !frame.mass_kg.is_finite()
            || frame.mass_kg <= 0.0
            || frame.relative_orbit.is_some_and(|orbit| !orbit.is_valid())
            || frame.orbit.is_some_and(|orbit| !orbit.is_valid())
        {
            return Err(format!(
                "edit would leave invalid orbital frame {}",
                frame.id
            ));
        }
        if frame.relative_orbit.is_some() {
            let children = frame_pair_children(frame.id, bodies, frames);
            if children.len() != 2 {
                return Err(format!(
                    "edit would leave orbital frame {} without its two-child pair",
                    frame.id
                ));
            }
            let child_mass_kg = children
                .iter()
                .map(|child| child_mass(*child, bodies, frames))
                .sum::<f64>();
            if !child_mass_kg.is_finite()
                || ((child_mass_kg - frame.mass_kg) / frame.mass_kg).abs() > 1.0e-12
            {
                return Err(format!(
                    "edit would desynchronize orbital frame {} mass",
                    frame.id
                ));
            }
        }
    }
    Ok(())
}

pub(in crate::presentation::scene) fn write_back_physical_records(
    bodies: Vec<BodyRecord>,
    frames: Vec<OrbitalFrameRecord>,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
) {
    for updated in bodies {
        if let Some(link) = presentation
            .bodies
            .iter()
            .find(|link| link.body_id == updated.id)
            && let Ok(mut body) = body_records.get_mut(link.domain_entity)
        {
            *body = updated;
        }
    }
    for updated in frames {
        if let Some(link) = presentation
            .frames
            .iter()
            .find(|link| link.id == updated.id)
            && let Ok(mut frame) = frame_records.get_mut(link.domain_entity)
        {
            *frame = updated;
        }
    }
}
