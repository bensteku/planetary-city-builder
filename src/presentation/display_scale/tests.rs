use super::*;
use crate::universe::OrbitElements;

#[test]
fn planetary_distance_mapping_is_monotonic_and_preserves_direction() {
    let scale = DisplayScale::default();
    let near = scale.map_orbital_offset(
        OrbitalPosition {
            x_m: ASTRONOMICAL_UNIT_M,
            y_m: 0.0,
            z_m: 0.0,
        },
        BodyKind::RockyPlanet,
        0.0,
        0.4,
    );
    let far = scale.map_orbital_offset(
        OrbitalPosition {
            x_m: 10.0 * ASTRONOMICAL_UNIT_M,
            y_m: 0.0,
            z_m: 0.0,
        },
        BodyKind::GasGiant,
        0.0,
        0.8,
    );
    let diagonal = scale.map_orbital_offset(
        OrbitalPosition {
            x_m: 3.0e8,
            y_m: 4.0e8,
            z_m: 0.0,
        },
        BodyKind::RockyPlanet,
        0.0,
        0.4,
    );

    assert!(near.x < far.x);
    assert!(diagonal.x > 0.0 && diagonal.y > 0.0);
    assert!((diagonal.y / diagonal.x - 4.0 / 3.0).abs() < 1.0e-6);
}

#[test]
fn moon_mapping_clears_parent_and_remains_parent_relative() {
    let scale = DisplayScale::default();
    let parent_radius = 0.5;
    let moon_radius = 0.12;
    let mapped = scale.map_orbital_offset(
        OrbitalPosition {
            x_m: 200_000_000.0,
            y_m: 0.0,
            z_m: 0.0,
        },
        BodyKind::RockyMoon,
        parent_radius,
        moon_radius,
    );

    assert!(mapped.x > parent_radius + moon_radius + MOON_ORBIT_CLEARANCE as f32);
    assert!(mapped.x < 2.0);
}

#[test]
fn body_sizes_are_class_appropriate_and_do_not_mutate_physical_values() {
    let scale = DisplayScale::default();
    let earth_radius_m = EARTH_RADIUS_M;
    let rocky = scale.map_body_radius(earth_radius_m, BodyKind::RockyPlanet);
    let gas = scale.map_body_radius(8.0 * earth_radius_m, BodyKind::GasGiant);
    let moon = scale.map_body_radius(0.3 * earth_radius_m, BodyKind::IcyMoon);
    let star = scale.map_body_radius(SOLAR_RADIUS_M, BodyKind::Star);

    assert!(gas > rocky && rocky > moon);
    assert!(star > gas);
    assert_eq!(earth_radius_m, EARTH_RADIUS_M);
}

#[test]
fn minor_moon_display_radius_is_monotonic_and_fits_host_local_scale() {
    let mut scale = DisplayScale::default();
    scale.set_mode(ScaleMode::Presentation);
    let small = scale.map_body_radius(3_000.0, BodyKind::MinorMoon);
    let large = scale.map_body_radius(30_000.0, BodyKind::MinorMoon);

    assert!(large > small);
    assert!(large < 0.001);
}

#[test]
fn path_and_animated_position_share_the_same_display_mapping() {
    let orbit = OrbitElements {
        semi_major_axis_m: ASTRONOMICAL_UNIT_M,
        eccentricity: 0.05,
        inclination_rad: 0.0,
        longitude_ascending_node_rad: 0.0,
        argument_of_periapsis_rad: 0.4,
        mean_anomaly_at_epoch_rad: 0.0,
        mean_motion_override_rad_s: None,
    };
    let period_s = orbit.period_s(1.0e20, 1.0e15);
    let animated = orbit
        .position_at_seconds(1.0e20, 1.0e15, period_s * 0.25)
        .unwrap();
    let path = orbit
        .position_at_mean_anomaly(std::f64::consts::FRAC_PI_2)
        .unwrap();
    let scale = DisplayScale::default();
    let animated_display = scale.map_orbital_offset(animated, BodyKind::RockyPlanet, 0.0, 0.4);
    let path_display = scale.map_orbital_offset(path, BodyKind::RockyPlanet, 0.0, 0.4);

    assert!((animated_display - path_display).length() < 1.0e-5);
}
