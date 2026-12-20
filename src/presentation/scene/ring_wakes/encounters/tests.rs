use super::{evaluate_ring_plane_nodes, orbit_plane_normal, record_ring_plane_nodes};
use crate::presentation::scene::ring_wake_diagnostics::RingWakeDiagnostics;
use crate::universe::OrbitElements;
use bevy::math::{DQuat, DVec3};

const TOTAL_MASS_KG: f64 = 5.972e24;
const HOST_MASS_KG: f64 = 5.971e24;
const HOST_RADIUS_M: f64 = 6.371e6;
const SEMI_MAJOR_AXIS_M: f64 = 1.0e8;
const ELAPSED_SECONDS: f64 = 12_345.0;

fn orbit(inclination_rad: f64, eccentricity: f64) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m: SEMI_MAJOR_AXIS_M,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad: 0.43,
        argument_of_periapsis_rad: 1.17,
        mean_anomaly_at_epoch_rad: 0.71,
        mean_motion_override_rad_s: None,
    }
}

fn tilted_ring_frame() -> DQuat {
    DQuat::from_rotation_y(0.37) * DQuat::from_rotation_x(-0.21)
}

fn periapsis_axis(orbit: OrbitElements) -> DVec3 {
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let (sin_periapsis, cos_periapsis) = orbit.argument_of_periapsis_rad.sin_cos();
    DVec3::new(
        cos_node * cos_periapsis - sin_node * sin_periapsis * cos_inclination,
        sin_node * cos_periapsis + cos_node * sin_periapsis * cos_inclination,
        sin_periapsis * sin_inclination,
    )
}

fn assert_near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "expected {actual} to be within {tolerance} of {expected}"
    );
}

#[test]
fn node_positions_satisfy_both_planes_and_keplerian_radius() {
    let orbit = orbit(0.72, 0.37);
    let ring_frame = tilted_ring_frame();
    let nodes = evaluate_ring_plane_nodes(
        orbit,
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        ring_frame,
        ELAPSED_SECONDS,
    )
    .expect("inclined orbit intersects the tilted ring plane");
    let orbit_normal = orbit_plane_normal(orbit).unwrap();
    let periapsis_axis = periapsis_axis(orbit);

    for node in [nodes.ascending, nodes.descending] {
        let position_system = ring_frame * node.position_ring_local_m;
        let radius_m = position_system.length();
        let cos_true_anomaly = periapsis_axis.dot(position_system) / radius_m;
        let expected_radius_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity.powi(2))
            / (1.0 + orbit.eccentricity * cos_true_anomaly);

        assert!(node.position_ring_local_m.z.abs() <= radius_m * 1.0e-12);
        assert!(orbit_normal.dot(position_system).abs() <= radius_m * 1.0e-12);
        assert_near(node.radius_m, expected_radius_m, radius_m * 2.0e-12);
        assert!(node.relative_velocity_ring_local_m_s.is_finite());
        assert!(node.normal_velocity_m_s.is_finite());
    }

    assert!(nodes.ascending.normal_velocity_m_s > 0.0);
    assert!(nodes.descending.normal_velocity_m_s < 0.0);
}

#[test]
fn node_event_times_bracket_now_and_reconstruct_each_crossing() {
    let orbit = orbit(0.84, 0.41);
    let ring_frame = tilted_ring_frame();
    let nodes = evaluate_ring_plane_nodes(
        orbit,
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        ring_frame,
        ELAPSED_SECONDS,
    )
    .expect("inclined orbit intersects the tilted ring plane");
    let period_s = orbit.period_with_total_mass_s(TOTAL_MASS_KG);
    let repeated = evaluate_ring_plane_nodes(
        orbit,
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        ring_frame,
        ELAPSED_SECONDS,
    )
    .unwrap();

    for (node, repeated_node) in [
        (nodes.ascending, repeated.ascending),
        (nodes.descending, repeated.descending),
    ] {
        assert!(node.time_before_s <= ELAPSED_SECONDS);
        assert!(node.time_after_s >= ELAPSED_SECONDS);
        assert_near(
            node.time_after_s - node.time_before_s,
            period_s,
            period_s * 1.0e-12,
        );
        assert_eq!(node.time_before_s, repeated_node.time_before_s);
        assert_eq!(node.time_after_s, repeated_node.time_after_s);
        assert_eq!(
            node.position_ring_local_m,
            repeated_node.position_ring_local_m
        );

        for event_time_s in [node.time_before_s, node.time_after_s] {
            let position = orbit
                .position_at_seconds_with_total_mass(TOTAL_MASS_KG, event_time_s)
                .unwrap();
            let position_ring_local =
                ring_frame.inverse() * DVec3::new(position.x_m, position.y_m, position.z_m);
            assert!(position_ring_local.z.abs() <= SEMI_MAJOR_AXIS_M * 1.0e-11);
            assert!(
                (position_ring_local - node.position_ring_local_m).length()
                    <= SEMI_MAJOR_AXIS_M * 1.0e-10
            );
        }
    }
}

#[test]
fn node_eligibility_accepts_both_one_or_neither_dense_band_crossings() {
    let orbit = orbit(0.68, 0.46);
    let ring_frame = tilted_ring_frame();
    let nodes = evaluate_ring_plane_nodes(
        orbit,
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        ring_frame,
        ELAPSED_SECONDS,
    )
    .unwrap();
    let radii = [nodes.ascending.radius_m, nodes.descending.radius_m];
    let smaller_radius = radii[0].min(radii[1]);
    let larger_radius = radii[0].max(radii[1]);
    let separation = larger_radius - smaller_radius;
    assert!(separation > SEMI_MAJOR_AXIS_M * 1.0e-3);

    let check_band = |inner_radius_m, outer_radius_m| {
        let mut diagnostics = RingWakeDiagnostics::default();
        assert!(record_ring_plane_nodes(
            orbit,
            TOTAL_MASS_KG,
            HOST_MASS_KG,
            ring_frame,
            ELAPSED_SECONDS,
            inner_radius_m,
            outer_radius_m,
            HOST_RADIUS_M,
            0.7,
            &mut diagnostics,
        ));
        diagnostics.inclined_node_intersects_dense_ring
    };

    assert_eq!(
        check_band(smaller_radius, larger_radius),
        Some(true),
        "band spanning both node radii should accept the encounter"
    );
    assert_eq!(
        check_band(
            smaller_radius - separation * 0.1,
            smaller_radius + separation * 0.1,
        ),
        Some(true),
        "band around only the inner node should accept the encounter"
    );
    assert_eq!(
        check_band(
            larger_radius + SEMI_MAJOR_AXIS_M * 0.01,
            larger_radius + SEMI_MAJOR_AXIS_M * 0.02,
        ),
        Some(false),
        "band beyond both nodes should reject the encounter"
    );
}

#[test]
fn retrograde_crossings_keep_ring_relative_ascending_and_descending_labels() {
    let orbit = orbit(2.42, 0.29);
    let nodes = evaluate_ring_plane_nodes(
        orbit,
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        tilted_ring_frame(),
        ELAPSED_SECONDS,
    )
    .expect("retrograde orbit intersects the tilted ring plane");

    assert!(nodes.ascending.normal_velocity_m_s > 0.0);
    assert!(nodes.descending.normal_velocity_m_s < 0.0);
    assert!(nodes.ascending.position_ring_local_m.is_finite());
    assert!(nodes.descending.position_ring_local_m.is_finite());
}

#[test]
fn parallel_and_ill_conditioned_near_coplanar_planes_are_rejected() {
    let ring_frame = DQuat::IDENTITY;
    for inclination_rad in [0.0, 0.5e-6] {
        assert!(
            evaluate_ring_plane_nodes(
                orbit(inclination_rad, 0.2),
                TOTAL_MASS_KG,
                HOST_MASS_KG,
                ring_frame,
                ELAPSED_SECONDS,
            )
            .is_none()
        );
    }

    let just_resolvable = evaluate_ring_plane_nodes(
        orbit(2.0e-6, 0.2),
        TOTAL_MASS_KG,
        HOST_MASS_KG,
        ring_frame,
        ELAPSED_SECONDS,
    )
    .expect("plane intersection above the degeneracy threshold should be finite");
    assert!(just_resolvable.ascending.position_ring_local_m.is_finite());
    assert!(just_resolvable.descending.position_ring_local_m.is_finite());
}
