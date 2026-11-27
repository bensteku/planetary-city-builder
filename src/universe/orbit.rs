use std::fmt;

use super::model::{BodyId, BodyRecord, OrbitElements, OrbitalFrameId, OrbitalFrameRecord};

const TAU: f64 = std::f64::consts::TAU;
const NEWTON_ITERATIONS: usize = 12;
const BISECTION_ITERATIONS: usize = 64;
const KEPLER_RESIDUAL_TOLERANCE: f64 = 1.0e-14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitalPosition {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl OrbitalPosition {
    pub const ZERO: Self = Self {
        x_m: 0.0,
        y_m: 0.0,
        z_m: 0.0,
    };
}

impl std::ops::Add for OrbitalPosition {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x_m: self.x_m + rhs.x_m,
            y_m: self.y_m + rhs.y_m,
            z_m: self.z_m + rhs.z_m,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OrbitEvaluationError {
    InvalidElements,
    InvalidMass,
    InvalidTime,
    InvalidPeriod,
}

impl fmt::Display for OrbitEvaluationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidElements => {
                write!(formatter, "orbit elements are outside supported bounds")
            }
            Self::InvalidMass => write!(formatter, "orbit masses must be finite and positive"),
            Self::InvalidTime => write!(formatter, "sandbox time must be finite"),
            Self::InvalidPeriod => write!(
                formatter,
                "derived orbital period is not finite and positive"
            ),
        }
    }
}

impl std::error::Error for OrbitEvaluationError {}

impl OrbitElements {
    /// Evaluate a two-body Keplerian ellipse relative to its parent at sandbox time `time_s`.
    ///
    /// The evaluator solves Kepler's equation with bounded Newton iteration and bisection
    /// fallback. It does not integrate a trajectory or model perturbations from other bodies.
    pub fn position_at_seconds(
        self,
        parent_mass_kg: f64,
        orbiting_mass_kg: f64,
        time_s: f64,
    ) -> Result<OrbitalPosition, OrbitEvaluationError> {
        self.position_at_seconds_with_total_mass(parent_mass_kg + orbiting_mass_kg, time_s)
    }

    /// Evaluate relative to a barycenter frame whose mass already includes the orbiting child.
    pub fn position_at_seconds_with_total_mass(
        self,
        total_mass_kg: f64,
        time_s: f64,
    ) -> Result<OrbitalPosition, OrbitEvaluationError> {
        if !time_s.is_finite() {
            return Err(OrbitEvaluationError::InvalidTime);
        }
        if !total_mass_kg.is_finite() || total_mass_kg <= 0.0 {
            return Err(OrbitEvaluationError::InvalidMass);
        }
        if !valid_elements(self) {
            return Err(OrbitEvaluationError::InvalidElements);
        }

        let period_s = self.period_with_total_mass_s(total_mass_kg);
        if !period_s.is_finite() || period_s <= 0.0 {
            return Err(OrbitEvaluationError::InvalidPeriod);
        }

        let phase_fraction = time_s.rem_euclid(period_s) / period_s;
        let mean_anomaly_rad =
            (self.mean_anomaly_at_epoch_rad + TAU * phase_fraction).rem_euclid(TAU);
        self.position_at_mean_anomaly(mean_anomaly_rad)
    }

    /// Evaluate the ellipse at a mean anomaly, relative to its parent and in meters.
    pub fn position_at_mean_anomaly(
        self,
        mean_anomaly_rad: f64,
    ) -> Result<OrbitalPosition, OrbitEvaluationError> {
        if !mean_anomaly_rad.is_finite() || !valid_elements(self) {
            return Err(OrbitEvaluationError::InvalidElements);
        }
        let mean_anomaly_rad = mean_anomaly_rad.rem_euclid(TAU);
        let eccentric_anomaly_rad = solve_eccentric_anomaly(mean_anomaly_rad, self.eccentricity);
        let (sin_e, cos_e) = eccentric_anomaly_rad.sin_cos();
        let x_perifocal_m = self.semi_major_axis_m * (cos_e - self.eccentricity);
        let y_perifocal_m =
            self.semi_major_axis_m * (1.0 - self.eccentricity * self.eccentricity).sqrt() * sin_e;
        let (sin_ascending, cos_ascending) = self.longitude_ascending_node_rad.sin_cos();
        let (sin_inclination, cos_inclination) = self.inclination_rad.sin_cos();
        let (sin_periapsis, cos_periapsis) = self.argument_of_periapsis_rad.sin_cos();

        let position = OrbitalPosition {
            x_m: (cos_ascending * cos_periapsis - sin_ascending * sin_periapsis * cos_inclination)
                * x_perifocal_m
                + (-cos_ascending * sin_periapsis
                    - sin_ascending * cos_periapsis * cos_inclination)
                    * y_perifocal_m,
            y_m: (sin_ascending * cos_periapsis + cos_ascending * sin_periapsis * cos_inclination)
                * x_perifocal_m
                + (-sin_ascending * sin_periapsis
                    + cos_ascending * cos_periapsis * cos_inclination)
                    * y_perifocal_m,
            z_m: sin_periapsis * sin_inclination * x_perifocal_m
                + cos_periapsis * sin_inclination * y_perifocal_m,
        };
        if position.x_m.is_finite() && position.y_m.is_finite() && position.z_m.is_finite() {
            Ok(position)
        } else {
            Err(OrbitEvaluationError::InvalidElements)
        }
    }
}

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
                        + if body.kind == super::model::BodyKind::Star {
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

fn valid_elements(orbit: OrbitElements) -> bool {
    orbit.is_valid()
}

fn solve_eccentric_anomaly(mean_anomaly_rad: f64, eccentricity: f64) -> f64 {
    if eccentricity == 0.0 {
        return mean_anomaly_rad;
    }

    let mut lower = 0.0;
    let mut upper = TAU;
    let mut eccentric_anomaly_rad = mean_anomaly_rad;
    for _ in 0..NEWTON_ITERATIONS {
        let residual =
            eccentric_anomaly_rad - eccentricity * eccentric_anomaly_rad.sin() - mean_anomaly_rad;
        if residual.abs() <= KEPLER_RESIDUAL_TOLERANCE {
            return eccentric_anomaly_rad;
        }
        if residual < 0.0 {
            lower = eccentric_anomaly_rad;
        } else {
            upper = eccentric_anomaly_rad;
        }

        let derivative = 1.0 - eccentricity * eccentric_anomaly_rad.cos();
        let newton_candidate = eccentric_anomaly_rad - residual / derivative;
        eccentric_anomaly_rad =
            if newton_candidate.is_finite() && newton_candidate > lower && newton_candidate < upper
            {
                newton_candidate
            } else {
                (lower + upper) * 0.5
            };
    }

    for _ in 0..BISECTION_ITERATIONS {
        eccentric_anomaly_rad = (lower + upper) * 0.5;
        let residual =
            eccentric_anomaly_rad - eccentricity * eccentric_anomaly_rad.sin() - mean_anomaly_rad;
        if residual.abs() <= KEPLER_RESIDUAL_TOLERANCE {
            break;
        }
        if residual < 0.0 {
            lower = eccentric_anomaly_rad;
        } else {
            upper = eccentric_anomaly_rad;
        }
    }
    eccentric_anomaly_rad
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::model::{BodyId, BodyKind, SystemId};

    fn orbit(eccentricity: f64) -> OrbitElements {
        OrbitElements {
            semi_major_axis_m: 2.0,
            eccentricity,
            inclination_rad: 0.0,
            longitude_ascending_node_rad: 0.0,
            argument_of_periapsis_rad: 0.0,
            mean_anomaly_at_epoch_rad: 0.0,
            mean_motion_override_rad_s: None,
        }
    }

    #[test]
    fn ellipse_reaches_periapsis_and_apoapsis_at_expected_times() {
        let orbit = orbit(0.2);
        let period_s = orbit.period_s(10.0, 1.0);
        let periapsis = orbit.position_at_seconds(10.0, 1.0, 0.0).unwrap();
        let apoapsis = orbit
            .position_at_seconds(10.0, 1.0, period_s * 0.5)
            .unwrap();

        assert!((periapsis.x_m - 1.6).abs() < 1.0e-12);
        assert!(periapsis.y_m.abs() < 1.0e-12);
        assert!((apoapsis.x_m + 2.4).abs() < 1.0e-12);
        assert!(apoapsis.y_m.abs() < 1.0e-12);
    }

    #[test]
    fn inclined_orbit_moves_above_and_below_the_ecliptic() {
        let mut inclined = orbit(0.0);
        inclined.inclination_rad = std::f64::consts::FRAC_PI_2;

        let position = inclined
            .position_at_mean_anomaly(std::f64::consts::FRAC_PI_2)
            .unwrap();

        assert!(position.x_m.abs() < 1.0e-12);
        assert!(position.y_m.abs() < 1.0e-12);
        assert!((position.z_m - inclined.semi_major_axis_m).abs() < 1.0e-12);

        let opposite_position = inclined
            .position_at_mean_anomaly(3.0 * std::f64::consts::FRAC_PI_2)
            .unwrap();
        assert!((opposite_position.z_m + inclined.semi_major_axis_m).abs() < 1.0e-12);
    }

    #[test]
    fn circular_and_elliptical_positions_repeat_at_their_period() {
        for eccentricity in [0.0, 0.07, 0.8, 0.99] {
            let orbit = orbit(eccentricity);
            let period_s = orbit.period_s(10.0, 1.0);
            let first = orbit.position_at_seconds(10.0, 1.0, 12_345.0).unwrap();
            let repeated = orbit
                .position_at_seconds(10.0, 1.0, 12_345.0 + period_s)
                .unwrap();
            assert!((first.x_m - repeated.x_m).abs() < 1.0e-11);
            assert!((first.y_m - repeated.y_m).abs() < 1.0e-11);
            assert!((first.z_m - repeated.z_m).abs() < 1.0e-11);
        }
    }

    #[test]
    fn system_positions_sum_parent_relative_moon_offsets() {
        let system_id = SystemId(5);
        let star_id = BodyId::star(system_id);
        let planet_id = BodyId::planet(system_id, 0);
        let moon_id = BodyId::moon(system_id, 0, 0);
        let bodies = vec![
            BodyRecord {
                id: star_id,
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
                orbit: None,
                orbit_is_override: false,
            },
            BodyRecord {
                id: planet_id,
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
            },
            BodyRecord {
                id: moon_id,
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

    #[test]
    fn evaluator_rejects_non_finite_time_and_unbound_orbits() {
        assert_eq!(
            orbit(0.1).position_at_seconds(10.0, 1.0, f64::INFINITY),
            Err(OrbitEvaluationError::InvalidTime)
        );
        assert_eq!(
            orbit(1.0).position_at_seconds(10.0, 1.0, 0.0),
            Err(OrbitEvaluationError::InvalidElements)
        );
    }
}
