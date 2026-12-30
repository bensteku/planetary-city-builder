use super::*;

fn localization(position_m: StarfieldPositionM) -> SystemLocalization {
    SystemLocalization::new(position_m, StarfieldRotation::IDENTITY)
        .expect("test localization is valid")
}

#[test]
fn parsec_reference_points_map_to_the_documented_display_distances() {
    let one_parsec = map_system_localization(localization(StarfieldPositionM::new(
        METERS_PER_PARSEC,
        0.0,
        0.0,
    )))
    .expect("one-parsec placement maps");
    let ten_parsecs = map_system_localization(localization(StarfieldPositionM::new(
        10.0 * METERS_PER_PARSEC,
        0.0,
        0.0,
    )))
    .expect("ten-parsec placement maps");

    assert!(
        one_parsec
            .position
            .value_du
            .abs_diff_eq(DVec3::new(30.0, 0.0, 0.0), 1.0e-12)
    );
    let expected_ten_parsecs = 30.0 * 11.0_f64.log2();
    assert!(
        ten_parsecs
            .position
            .value_du
            .abs_diff_eq(DVec3::new(expected_ten_parsecs, 0.0, 0.0), 1.0e-11)
    );
}

#[test]
fn mapping_keeps_high_precision_direction_and_caps_display_radius() {
    let distant = map_system_localization(localization(StarfieldPositionM::new(
        0.0, -6.0e307, 8.0e307,
    )))
    .expect("large finite placement maps");
    let invalid_scale = marker_radius_display_units(f32::NAN);
    let expected_radius = 30.0 * (1.0e308 / METERS_PER_PARSEC).ln_1p() / std::f64::consts::LN_2;

    assert!(distant.position.value_du.length() <= MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS);
    assert!((distant.position.value_du.length() - expected_radius).abs() < 1.0e-9);
    assert!(distant.position.value_du.x.abs() < 1.0e-12);
    assert!((distant.position.value_du.y / expected_radius + 0.6).abs() < 1.0e-12);
    assert!((distant.position.value_du.z / expected_radius - 0.8).abs() < 1.0e-12);
    assert!(invalid_scale.is_none());
    assert_eq!(marker_radius_display_units(1.0), Some(0.57));
}

#[test]
fn camera_relative_narrowing_happens_after_display_space_subtraction() {
    let view_origin =
        InterstellarDisplayPosition::from_display_units(DVec3::new(9_000.0, -8_000.0, 7_000.0))
            .expect("view origin is finite");
    let marker_position =
        InterstellarDisplayPosition::from_display_units(DVec3::new(9_000.25, -8_001.0, 7_002.0))
            .expect("marker position is finite");

    assert_eq!(
        marker_position.relative_to(view_origin),
        Some(DVec3::new(0.25, -1.0, 2.0))
    );
}
