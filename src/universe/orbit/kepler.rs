use bevy::math::DVec3;
use std::fmt;

use super::super::model::OrbitElements;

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

    /// Evaluate the Keplerian velocity relative to the parent at sandbox time `time_s`.
    ///
    /// The returned vector is in the shared system frame and uses meters per second. It is the
    /// analytic derivative of `position_at_seconds_with_total_mass`, including any authored mean
    /// motion override.
    pub fn velocity_at_seconds_with_total_mass(
        self,
        total_mass_kg: f64,
        time_s: f64,
    ) -> Result<DVec3, OrbitEvaluationError> {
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
        let eccentric_anomaly_rad = solve_eccentric_anomaly(mean_anomaly_rad, self.eccentricity);
        let (sin_e, cos_e) = eccentric_anomaly_rad.sin_cos();
        let eccentric_anomaly_rate =
            self.mean_motion_for_total_mass(total_mass_kg) / (1.0 - self.eccentricity * cos_e);
        let x_velocity_perifocal = -self.semi_major_axis_m * sin_e * eccentric_anomaly_rate;
        let y_velocity_perifocal = self.semi_major_axis_m
            * (1.0 - self.eccentricity * self.eccentricity).sqrt()
            * cos_e
            * eccentric_anomaly_rate;

        let (sin_ascending, cos_ascending) = self.longitude_ascending_node_rad.sin_cos();
        let (sin_inclination, cos_inclination) = self.inclination_rad.sin_cos();
        let (sin_periapsis, cos_periapsis) = self.argument_of_periapsis_rad.sin_cos();
        let velocity = DVec3::new(
            (cos_ascending * cos_periapsis - sin_ascending * sin_periapsis * cos_inclination)
                * x_velocity_perifocal
                + (-cos_ascending * sin_periapsis
                    - sin_ascending * cos_periapsis * cos_inclination)
                    * y_velocity_perifocal,
            (sin_ascending * cos_periapsis + cos_ascending * sin_periapsis * cos_inclination)
                * x_velocity_perifocal
                + (-sin_ascending * sin_periapsis
                    + cos_ascending * cos_periapsis * cos_inclination)
                    * y_velocity_perifocal,
            sin_periapsis * sin_inclination * x_velocity_perifocal
                + cos_periapsis * sin_inclination * y_velocity_perifocal,
        );
        if velocity.is_finite() {
            Ok(velocity)
        } else {
            Err(OrbitEvaluationError::InvalidElements)
        }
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
