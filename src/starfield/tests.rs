use super::*;

#[test]
fn prototype_observer_is_at_starfield_origin() {
    assert!(STARFIELD_PROTOTYPE_VIEW_INPUT.validate().is_ok());
    assert_eq!(
        STARFIELD_PROTOTYPE_VIEW_INPUT.observer_position_m,
        StarfieldPositionM::ORIGIN
    );
}

#[test]
fn sol_position_is_opposite_the_origin_placement_vector() {
    let placement = StarfieldOriginPlacement {
        sol_to_origin_m: StarfieldOffsetM::new(1.0e16, -2.0e16, 3.0e15),
    };

    assert_eq!(
        placement.sol_position_m(),
        Some(StarfieldPositionM::new(-1.0e16, 2.0e16, -3.0e15))
    );
}

#[test]
fn observer_input_rejects_non_finite_positions() {
    let input = StarfieldViewInput {
        observer_position_m: StarfieldPositionM::new(f64::NAN, 0.0, 0.0),
        system_to_starfield_rotation: StarfieldRotation::IDENTITY,
    };

    assert_eq!(
        input.validate(),
        Err(StarfieldFrameError::NonFiniteObserverPosition)
    );
}

#[test]
fn view_direction_subtracts_and_rotates_large_starfield_positions_before_narrowing() {
    let coordinate_m = 72_057_594_037_927_936.0;
    let observer_position_m = StarfieldPositionM::new(coordinate_m, coordinate_m, 0.0);
    let view_input = StarfieldViewInput {
        observer_position_m,
        system_to_starfield_rotation: StarfieldRotation {
            x: 0.0,
            y: 0.0,
            z: std::f64::consts::FRAC_1_SQRT_2,
            w: std::f64::consts::FRAC_1_SQRT_2,
        },
    };
    let source_position_m =
        StarfieldPositionM::new(coordinate_m + 3.0e9, coordinate_m + 4.0e9, 0.0);

    assert_eq!(observer_position_m.x_m as f32, source_position_m.x_m as f32);
    assert_eq!(observer_position_m.y_m as f32, source_position_m.y_m as f32);
    let direction = view_input
        .direction_to(source_position_m)
        .expect("nonzero finite source offset");
    assert!((direction.x_m - 0.8).abs() < 1.0e-12);
    assert!((direction.y_m + 0.6).abs() < 1.0e-12);
    assert!(direction.z_m.abs() < 1.0e-12);
}

#[test]
fn spherical_bounds_keep_background_beyond_playable_region_and_gap() {
    let bounds = SphericalStarfieldBounds {
        playable_radius_m: 100.0,
        background_gap_m: 20.0,
    };

    assert!(bounds.contains_playable_position(StarfieldPositionM::new(100.0, 0.0, 0.0)));
    assert!(!bounds.contains_playable_position(StarfieldPositionM::new(100.01, 0.0, 0.0)));
    assert!(!bounds.accepts_background_position(StarfieldPositionM::new(119.99, 0.0, 0.0)));
    assert!(bounds.accepts_background_position(StarfieldPositionM::new(120.0, 0.0, 0.0)));
}

#[test]
fn spherical_bounds_reject_non_finite_or_non_positive_settings() {
    for bounds in [
        SphericalStarfieldBounds {
            playable_radius_m: 0.0,
            background_gap_m: 1.0,
        },
        SphericalStarfieldBounds {
            playable_radius_m: f64::INFINITY,
            background_gap_m: 1.0,
        },
        SphericalStarfieldBounds {
            playable_radius_m: 1.0,
            background_gap_m: f64::NAN,
        },
    ] {
        assert!(bounds.validate().is_err());
    }
}
