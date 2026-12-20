use crate::universe::{GRAVITATIONAL_CONSTANT, OrbitElements};
use bevy::math::{DQuat, DVec3};

const TAU: f64 = std::f64::consts::TAU;
const NODE_PARALLEL_EPSILON: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug)]
pub(in crate::presentation::scene::ring_wakes) struct RingPlaneNode {
    pub(super) radius_m: f64,
    pub(super) time_before_s: f64,
    pub(super) time_after_s: f64,
    pub(super) position_ring_local_m: DVec3,
    pub(super) relative_velocity_ring_local_m_s: DVec3,
    pub(super) normal_velocity_m_s: f64,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::presentation::scene::ring_wakes) struct RingPlaneNodes {
    pub(super) ascending: RingPlaneNode,
    pub(super) descending: RingPlaneNode,
}

/// Evaluate both intersections of a fixed Keplerian orbit plane with the ring plane.
/// Node radii and velocities are invariant across revolutions. Adjacent event times
/// are reconstructed from mean motion and absolute sandbox time.
pub(in crate::presentation::scene::ring_wakes) fn evaluate_ring_plane_nodes(
    orbit: OrbitElements,
    total_mass_kg: f64,
    host_mass_kg: f64,
    ring_frame: DQuat,
    elapsed_seconds: f64,
) -> Option<RingPlaneNodes> {
    if !orbit.is_valid()
        || !total_mass_kg.is_finite()
        || total_mass_kg <= 0.0
        || !host_mass_kg.is_finite()
        || host_mass_kg <= 0.0
        || !elapsed_seconds.is_finite()
    {
        return None;
    }

    let ring_normal = (ring_frame * DVec3::Z).try_normalize()?;
    let orbit_normal = orbit_plane_normal(orbit)?;
    let node_intersection_axis = orbit_normal.cross(ring_normal);
    if node_intersection_axis.length_squared() <= NODE_PARALLEL_EPSILON {
        return None;
    }
    let node_axis = node_intersection_axis.normalize();

    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let (sin_periapsis, cos_periapsis) = orbit.argument_of_periapsis_rad.sin_cos();
    let periapsis_axis = DVec3::new(
        cos_node * cos_periapsis - sin_node * sin_periapsis * cos_inclination,
        sin_node * cos_periapsis + cos_node * sin_periapsis * cos_inclination,
        sin_periapsis * sin_inclination,
    );
    let transverse_axis = orbit_normal.cross(periapsis_axis).try_normalize()?;

    let mean_motion = orbit.mean_motion_for_total_mass(total_mass_kg);
    let period = orbit.period_with_total_mass_s(total_mass_kg);
    if !mean_motion.is_finite() || mean_motion <= 0.0 || !period.is_finite() || period <= 0.0 {
        return None;
    }
    let current_mean_anomaly = (orbit.mean_anomaly_at_epoch_rad
        + TAU * elapsed_seconds.rem_euclid(period) / period)
        .rem_euclid(TAU);

    let mut nodes = [None, None];
    for direction in [node_axis, -node_axis] {
        let true_anomaly = direction
            .dot(transverse_axis)
            .atan2(direction.dot(periapsis_axis))
            .rem_euclid(TAU);
        let (sin_true, cos_true) = true_anomaly.sin_cos();
        let eccentric_anomaly = ((1.0 - orbit.eccentricity * orbit.eccentricity).sqrt() * sin_true)
            .atan2(orbit.eccentricity + cos_true)
            .rem_euclid(TAU);
        let node_mean_anomaly =
            (eccentric_anomaly - orbit.eccentricity * eccentric_anomaly.sin()).rem_euclid(TAU);
        let radius_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity.powi(2))
            / (1.0 + orbit.eccentricity * cos_true);
        let until_next_s = (node_mean_anomaly - current_mean_anomaly).rem_euclid(TAU) / mean_motion;
        let time_after_s = elapsed_seconds + until_next_s;
        let time_before_s = time_after_s - period;
        if !radius_m.is_finite()
            || radius_m <= 0.0
            || !time_before_s.is_finite()
            || !time_after_s.is_finite()
        {
            return None;
        }

        let position_system_m = direction * radius_m;
        // Keplerian speed scale in physical meters/second (semi-major axis in meters × mean motion in 1/s).
        let velocity_scale =
            orbit.semi_major_axis_m * mean_motion / (1.0 - orbit.eccentricity.powi(2)).sqrt();
        let velocity_system_m_s = velocity_scale
            * (-sin_true * periapsis_axis + (orbit.eccentricity + cos_true) * transverse_axis);
        if !velocity_system_m_s.is_finite() {
            return None;
        }
        let position_ring_local_m = ring_frame.inverse() * position_system_m;
        let velocity_ring_local_m_s = ring_frame.inverse() * velocity_system_m_s;
        let ring_radius_m = position_ring_local_m.truncate().length();
        let ring_speed_m_s = (GRAVITATIONAL_CONSTANT * host_mass_kg / ring_radius_m).sqrt();
        if !ring_radius_m.is_finite() || ring_radius_m <= 0.0 || !ring_speed_m_s.is_finite() {
            return None;
        }
        let ring_velocity_m_s = DVec3::new(
            -position_ring_local_m.y / ring_radius_m * ring_speed_m_s,
            position_ring_local_m.x / ring_radius_m * ring_speed_m_s,
            0.0,
        );
        let relative_velocity_ring_local_m_s = velocity_ring_local_m_s - ring_velocity_m_s;
        let normal_velocity_m_s = relative_velocity_ring_local_m_s.z;
        let node = RingPlaneNode {
            radius_m: ring_radius_m,
            time_before_s,
            time_after_s,
            position_ring_local_m,
            relative_velocity_ring_local_m_s,
            normal_velocity_m_s,
        };
        let target = if normal_velocity_m_s >= 0.0 { 0 } else { 1 };
        nodes[target] = Some(node);
    }

    Some(RingPlaneNodes {
        ascending: nodes[0]?,
        descending: nodes[1]?,
    })
}

pub(in crate::presentation::scene::ring_wakes) fn orbit_plane_normal(
    orbit: OrbitElements,
) -> Option<DVec3> {
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    DVec3::new(
        sin_node * sin_inclination,
        -cos_node * sin_inclination,
        cos_inclination,
    )
    .try_normalize()
}
