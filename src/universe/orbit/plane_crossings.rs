use super::super::model::OrbitElements;
use bevy::math::DVec3;

const COPLANAR_SINE_EPSILON: f64 = 1.0e-10;

/// One exact crossing of an analytic Kepler orbit through an arbitrary fixed plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitalPlaneCrossing {
    pub true_anomaly_rad: f64,
    pub mean_anomaly_rad: f64,
    pub radius_m: f64,
    pub position_m: DVec3,
    pub velocity_m_s: DVec3,
    /// Signed time from the crossing to the current epoch: negative before, positive after.
    pub time_from_crossing_s: f64,
    pub normal_velocity_m_s: f64,
    pub ascending: bool,
}

/// Find the two plane crossings around an ellipse at `elapsed_seconds`.
///
/// A coplanar orbit has no isolated pair of crossings and returns `None`. Plane-normal sign
/// determines which crossing is ascending; the orbital elements retain prograde/retrograde
/// orientation, and an authored mean-motion override is used for event timing.
pub fn orbital_plane_crossings(
    orbit: OrbitElements,
    total_mass_kg: f64,
    plane_normal: DVec3,
    elapsed_seconds: f64,
) -> Option<[OrbitalPlaneCrossing; 2]> {
    let normal = plane_normal.try_normalize()?;
    let mean_motion = orbit.mean_motion_for_total_mass(total_mass_kg);
    let period_s = std::f64::consts::TAU / mean_motion;
    if !orbit.is_valid()
        || !total_mass_kg.is_finite()
        || total_mass_kg <= 0.0
        || !elapsed_seconds.is_finite()
        || !mean_motion.is_finite()
        || mean_motion <= 0.0
        || !period_s.is_finite()
        || period_s <= 0.0
    {
        return None;
    }

    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let (sin_periapsis, cos_periapsis) = orbit.argument_of_periapsis_rad.sin_cos();
    let periapsis_axis = DVec3::new(
        cos_node * cos_periapsis - sin_node * sin_periapsis * cos_inclination,
        sin_node * cos_periapsis + cos_node * sin_periapsis * cos_inclination,
        sin_periapsis * sin_inclination,
    );
    let quadrature_axis = DVec3::new(
        -cos_node * sin_periapsis - sin_node * cos_periapsis * cos_inclination,
        -sin_node * sin_periapsis + cos_node * cos_periapsis * cos_inclination,
        cos_periapsis * sin_inclination,
    );
    let height_cosine = normal.dot(periapsis_axis);
    let height_sine = normal.dot(quadrature_axis);
    if height_cosine.hypot(height_sine) <= COPLANAR_SINE_EPSILON {
        return None;
    }

    let first_true_anomaly = (-height_cosine)
        .atan2(height_sine)
        .rem_euclid(std::f64::consts::TAU);
    let true_anomalies = [
        first_true_anomaly,
        (first_true_anomaly + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU),
    ];
    let phase_fraction = elapsed_seconds.rem_euclid(period_s) / period_s;
    let current_mean_anomaly = (orbit.mean_anomaly_at_epoch_rad
        + std::f64::consts::TAU * phase_fraction)
        .rem_euclid(std::f64::consts::TAU);

    let crossings = true_anomalies.map(|true_anomaly_rad| {
        let eccentric_anomaly_rad =
            true_to_eccentric_anomaly(true_anomaly_rad, orbit.eccentricity)?;
        let mean_anomaly_rad = (eccentric_anomaly_rad
            - orbit.eccentricity * eccentric_anomaly_rad.sin())
        .rem_euclid(std::f64::consts::TAU);
        let signed_phase_delta = signed_angle_delta(current_mean_anomaly - mean_anomaly_rad);
        let time_from_crossing_s = signed_phase_delta / mean_motion;
        let time_from_epoch_s = (mean_anomaly_rad - orbit.mean_anomaly_at_epoch_rad)
            .rem_euclid(std::f64::consts::TAU)
            / mean_motion;
        let orbital_position = orbit.position_at_mean_anomaly(mean_anomaly_rad).ok()?;
        let position = DVec3::new(
            orbital_position.x_m,
            orbital_position.y_m,
            orbital_position.z_m,
        );
        let velocity = orbit
            .velocity_at_seconds_with_total_mass(total_mass_kg, time_from_epoch_s)
            .ok()?;
        let radius_m = position.length();
        let normal_velocity_m_s = velocity.dot(normal);
        (radius_m.is_finite()
            && position.is_finite()
            && velocity.is_finite()
            && time_from_crossing_s.is_finite()
            && normal_velocity_m_s.is_finite())
        .then_some(OrbitalPlaneCrossing {
            true_anomaly_rad,
            mean_anomaly_rad,
            radius_m,
            position_m: position,
            velocity_m_s: velocity,
            time_from_crossing_s,
            normal_velocity_m_s,
            ascending: normal_velocity_m_s > 0.0,
        })
    });

    Some([crossings[0]?, crossings[1]?])
}

fn true_to_eccentric_anomaly(true_anomaly_rad: f64, eccentricity: f64) -> Option<f64> {
    let denominator = 1.0 + eccentricity * true_anomaly_rad.cos();
    if !denominator.is_finite() || denominator <= 0.0 {
        return None;
    }
    let cosine = (eccentricity + true_anomaly_rad.cos()) / denominator;
    let sine = (1.0 - eccentricity * eccentricity).sqrt() * true_anomaly_rad.sin() / denominator;
    let anomaly = sine.atan2(cosine).rem_euclid(std::f64::consts::TAU);
    anomaly.is_finite().then_some(anomaly)
}

fn signed_angle_delta(angle_rad: f64) -> f64 {
    let wrapped = angle_rad.rem_euclid(std::f64::consts::TAU);
    if wrapped > std::f64::consts::PI {
        wrapped - std::f64::consts::TAU
    } else {
        wrapped
    }
}
