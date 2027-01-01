use std::fmt;

use super::super::model::{BodyId, BodyRecord, OrbitalFrameId, OrbitalFrameRecord};
use super::kepler::{OrbitEvaluationError, OrbitalPosition};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SystemPositionError {
    InvalidTime,
    DuplicateBodyId(BodyId),
    DuplicateFrameId(OrbitalFrameId),
    MissingParent(BodyId),
    MissingFrame(BodyId),
    ParentMustPrecedeChild(BodyId),
    FrameParentMustPrecedeChild(OrbitalFrameId),
    InvalidParentRelation(BodyId),
    Orbit(OrbitEvaluationError),
}

impl fmt::Display for SystemPositionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTime => write!(formatter, "sandbox time must be finite"),
            Self::DuplicateBodyId(id) => write!(formatter, "duplicate body ID {id}"),
            Self::DuplicateFrameId(id) => write!(formatter, "duplicate orbital frame ID {id}"),
            Self::MissingParent(id) => write!(formatter, "body {id} has no generated parent"),
            Self::MissingFrame(id) => write!(formatter, "body {id} has no generated orbital frame"),
            Self::ParentMustPrecedeChild(id) => {
                write!(formatter, "parent of {id} must precede it in the body list")
            }
            Self::FrameParentMustPrecedeChild(id) => {
                write!(
                    formatter,
                    "parent frame of {id} must precede it in the frame list"
                )
            }
            Self::InvalidParentRelation(id) => {
                write!(
                    formatter,
                    "body {id} has an invalid or ambiguous parent relation"
                )
            }
            Self::Orbit(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for SystemPositionError {}

impl From<OrbitEvaluationError> for SystemPositionError {
    fn from(error: OrbitEvaluationError) -> Self {
        Self::Orbit(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemBodyPosition {
    pub body_id: BodyId,
    pub local_position_m: OrbitalPosition,
    pub system_position_m: OrbitalPosition,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemFramePosition {
    pub frame_id: OrbitalFrameId,
    pub local_position_m: OrbitalPosition,
    pub system_position_m: OrbitalPosition,
}

/// Evaluate all records in parent-before-child order, reusing the caller's output allocation.
pub fn evaluate_system_positions(
    bodies: &[BodyRecord],
    time_s: f64,
    output: &mut Vec<SystemBodyPosition>,
) -> Result<(), SystemPositionError> {
    if !time_s.is_finite() {
        return Err(SystemPositionError::InvalidTime);
    }
    output.clear();
    if output.capacity() < bodies.len() {
        output.reserve(bodies.len());
    }

    for (body_index, body) in bodies.iter().enumerate() {
        if bodies[..body_index]
            .iter()
            .any(|previous| previous.id == body.id)
        {
            return Err(SystemPositionError::DuplicateBodyId(body.id));
        }

        let (local_position_m, system_position_m) = match (body.parent, body.orbit) {
            (None, None) => (OrbitalPosition::ZERO, OrbitalPosition::ZERO),
            (None, Some(_)) => return Err(SystemPositionError::MissingParent(body.id)),
            (Some(parent_id), Some(orbit)) => {
                let Some(parent_index) = bodies[..body_index]
                    .iter()
                    .position(|candidate| candidate.id == parent_id)
                else {
                    if bodies[body_index + 1..]
                        .iter()
                        .any(|candidate| candidate.id == parent_id)
                    {
                        return Err(SystemPositionError::ParentMustPrecedeChild(body.id));
                    }
                    return Err(SystemPositionError::MissingParent(body.id));
                };
                let parent = &bodies[parent_index];
                let local = orbit.position_at_seconds(parent.mass_kg, body.mass_kg, time_s)?;
                (local, output[parent_index].system_position_m + local)
            }
            (Some(_), None) => return Err(SystemPositionError::MissingParent(body.id)),
        };
        output.push(SystemBodyPosition {
            body_id: body.id,
            local_position_m,
            system_position_m,
        });
    }
    Ok(())
}

/// Evaluate bodies and structural barycenter frames in their canonical parent-before-child order.
/// This is the headless counterpart of the live scene evaluator.
pub fn evaluate_system_positions_with_frames(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    time_s: f64,
    body_output: &mut Vec<SystemBodyPosition>,
    frame_output: &mut Vec<SystemFramePosition>,
) -> Result<(), SystemPositionError> {
    if !time_s.is_finite() {
        return Err(SystemPositionError::InvalidTime);
    }
    body_output.clear();
    frame_output.clear();
    body_output.reserve(bodies.len());
    frame_output.reserve(frames.len());

    for (frame_index, frame) in frames.iter().enumerate() {
        if frames[..frame_index]
            .iter()
            .any(|previous| previous.id == frame.id)
        {
            return Err(SystemPositionError::DuplicateFrameId(frame.id));
        }
        let (local_position_m, system_position_m) = match (frame.parent_frame, frame.orbit) {
            (None, None) => (OrbitalPosition::ZERO, OrbitalPosition::ZERO),
            (None, Some(_)) => {
                return Err(SystemPositionError::FrameParentMustPrecedeChild(frame.id));
            }
            (Some(parent_id), Some(orbit)) => {
                let Some(parent_index) = frames[..frame_index]
                    .iter()
                    .position(|candidate| candidate.id == parent_id)
                else {
                    return Err(SystemPositionError::FrameParentMustPrecedeChild(frame.id));
                };
                let local = orbit
                    .position_at_seconds_with_total_mass(frames[parent_index].mass_kg, time_s)?;
                (local, frame_output[parent_index].system_position_m + local)
            }
            (Some(_), None) => {
                return Err(SystemPositionError::FrameParentMustPrecedeChild(frame.id));
            }
        };
        frame_output.push(SystemFramePosition {
            frame_id: frame.id,
            local_position_m,
            system_position_m,
        });
    }

    for (body_index, body) in bodies.iter().enumerate() {
        if bodies[..body_index]
            .iter()
            .any(|previous| previous.id == body.id)
        {
            return Err(SystemPositionError::DuplicateBodyId(body.id));
        }
        let (local_position_m, system_position_m) =
            match (body.parent, body.parent_frame, body.orbit) {
                (None, None, None) => (OrbitalPosition::ZERO, OrbitalPosition::ZERO),
                (Some(parent_id), None, Some(orbit)) => {
                    let Some(parent_index) = bodies[..body_index]
                        .iter()
                        .position(|candidate| candidate.id == parent_id)
                    else {
                        if bodies[body_index + 1..]
                            .iter()
                            .any(|candidate| candidate.id == parent_id)
                        {
                            return Err(SystemPositionError::ParentMustPrecedeChild(body.id));
                        }
                        return Err(SystemPositionError::MissingParent(body.id));
                    };
                    let parent = &bodies[parent_index];
                    let local = orbit.position_at_seconds(parent.mass_kg, body.mass_kg, time_s)?;
                    (local, body_output[parent_index].system_position_m + local)
                }
                (None, Some(frame_id), Some(orbit)) => {
                    let Some(frame_index) = frames.iter().position(|frame| frame.id == frame_id)
                    else {
                        return Err(SystemPositionError::MissingFrame(body.id));
                    };
                    let parent_mass_kg = frames[frame_index].mass_kg
                        + if body.kind.is_system_center() {
                            0.0
                        } else {
                            body.mass_kg
                        };
                    let local =
                        orbit.position_at_seconds_with_total_mass(parent_mass_kg, time_s)?;
                    (local, frame_output[frame_index].system_position_m + local)
                }
                (Some(_), Some(_), _)
                | (Some(_), None, None)
                | (None, Some(_), None)
                | (None, None, Some(_)) => {
                    return Err(SystemPositionError::InvalidParentRelation(body.id));
                }
            };
        body_output.push(SystemBodyPosition {
            body_id: body.id,
            local_position_m,
            system_position_m,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{BodyKind, OrbitElements, SystemId};
    #[test]
    fn system_positions_sum_parent_relative_moon_offsets() {
        let system_id = SystemId(5);
        let star_id = BodyId::star(system_id);
        let planet_id = BodyId::planet(system_id, 0);
        let moon_id = BodyId::moon(system_id, 0, 0);
        let bodies = vec![
            BodyRecord {
                id: star_id,
                name: star_id.to_string(),
                parent: None,
                parent_frame: None,
                kind: BodyKind::Star,
                mass_kg: 10.0,
                radius_m: 1.0,
                luminosity_w: Some(1.0),
                luminosity_is_override: false,
                radius_is_override: false,
                mass_is_override: false,
                spin: crate::universe::model::SpinState::default(),
                spin_is_override: false,
                accretion_disk: None,
                orbit: None,
                orbit_is_override: false,
                minor_body_shape: None,
                minor_moon_properties: None,
                ring_generation: None,
                major_moon_population: None,
            },
            BodyRecord {
                id: planet_id,
                name: planet_id.to_string(),
                parent: Some(star_id),
                parent_frame: None,
                kind: BodyKind::RockyPlanet,
                mass_kg: 1.0,
                radius_m: 0.5,
                luminosity_w: None,
                luminosity_is_override: false,
                radius_is_override: false,
                mass_is_override: false,
                spin: crate::universe::model::SpinState::default(),
                spin_is_override: false,
                accretion_disk: None,
                orbit: Some(OrbitElements {
                    semi_major_axis_m: 10.0,
                    eccentricity: 0.2,
                    inclination_rad: 0.0,
                    longitude_ascending_node_rad: 0.0,
                    argument_of_periapsis_rad: 0.0,
                    mean_anomaly_at_epoch_rad: 0.0,
                    mean_motion_override_rad_s: None,
                }),
                orbit_is_override: false,
                minor_body_shape: None,
                minor_moon_properties: None,
                ring_generation: None,
                major_moon_population: None,
            },
            BodyRecord {
                id: moon_id,
                name: moon_id.to_string(),
                parent: Some(planet_id),
                parent_frame: None,
                kind: BodyKind::RockyMoon,
                mass_kg: 0.01,
                radius_m: 0.1,
                luminosity_w: None,
                luminosity_is_override: false,
                radius_is_override: false,
                mass_is_override: false,
                spin: crate::universe::model::SpinState::default(),
                spin_is_override: false,
                accretion_disk: None,
                orbit: Some(OrbitElements {
                    semi_major_axis_m: 1.0,
                    eccentricity: 0.1,
                    inclination_rad: 0.0,
                    longitude_ascending_node_rad: 0.0,
                    argument_of_periapsis_rad: 0.0,
                    mean_anomaly_at_epoch_rad: 0.0,
                    mean_motion_override_rad_s: None,
                }),
                orbit_is_override: false,
                minor_body_shape: None,
                minor_moon_properties: None,
                ring_generation: None,
                major_moon_population: None,
            },
        ];
        let mut positions = Vec::new();
        evaluate_system_positions(&bodies, 0.0, &mut positions).unwrap();

        let planet_position = positions[1].system_position_m;
        let moon = positions[2];
        assert_eq!(positions[2].body_id, moon_id);
        assert_eq!(moon.local_position_m.x_m, 0.9);
        assert_eq!(moon.local_position_m.y_m, 0.0);
        assert!((moon.system_position_m.x_m - (planet_position.x_m + 0.9)).abs() < 1.0e-12);
    }
}
