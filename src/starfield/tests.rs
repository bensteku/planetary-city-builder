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
