use super::*;

fn settings(source_count: u32) -> StarfieldGenerationSettings {
    StarfieldGenerationSettings {
        bounds: SphericalStarfieldBounds {
            playable_radius_m: 100.0,
            background_gap_m: 20.0,
        },
        source_count,
        population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
        origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e15, 2.0e15),
        background_distance_from_origin_m: StarfieldDistanceRangeM::new(150.0, 10_000.0),
    }
}

#[test]
fn same_seed_and_settings_reproduce_canonical_starfield_data() {
    let first = generate_starfield(81, settings(128)).expect("valid starfield settings");
    let second = generate_starfield(81, settings(128)).expect("valid starfield settings");

    assert_eq!(first, second);
    assert_eq!(first.generator_version, STARFIELD_GENERATOR_VERSION);
    assert_eq!(first.synthetic_stars.len(), 128);
}

#[test]
fn different_seeds_change_the_generated_starfield() {
    let first = generate_starfield(81, settings(64)).expect("valid starfield settings");
    let second = generate_starfield(82, settings(64)).expect("valid starfield settings");

    assert_ne!(first.origin_placement, second.origin_placement);
    assert_ne!(first.synthetic_stars, second.synthetic_stars);
}

#[test]
fn source_streams_are_stable_when_population_size_changes() {
    let larger = generate_starfield(902, settings(64)).expect("valid starfield settings");
    let smaller = generate_starfield(902, settings(32)).expect("valid starfield settings");

    assert_eq!(larger.origin_placement, smaller.origin_placement);
    assert_eq!(
        &larger.synthetic_stars[..smaller.synthetic_stars.len()],
        smaller.synthetic_stars
    );
}

#[test]
fn changing_distance_envelope_does_not_reshuffle_direction_or_appearance() {
    let baseline = generate_starfield(117, settings(40)).expect("valid starfield settings");
    let mut changed_settings = settings(40);
    changed_settings.background_distance_from_origin_m =
        StarfieldDistanceRangeM::new(300.0, 20_000.0);
    let changed = generate_starfield(117, changed_settings).expect("valid starfield settings");

    for (baseline, changed) in baseline
        .synthetic_stars
        .iter()
        .zip(&changed.synthetic_stars)
    {
        assert_eq!(baseline.id, changed.id);
        let baseline_distance = baseline.position_m.distance_from_origin_m().unwrap();
        let changed_distance = changed.position_m.distance_from_origin_m().unwrap();
        let baseline_direction = [
            baseline.position_m.x_m / baseline_distance,
            baseline.position_m.y_m / baseline_distance,
            baseline.position_m.z_m / baseline_distance,
        ];
        let changed_direction = [
            changed.position_m.x_m / changed_distance,
            changed.position_m.y_m / changed_distance,
            changed.position_m.z_m / changed_distance,
        ];
        for (baseline_component, changed_component) in
            baseline_direction.into_iter().zip(changed_direction)
        {
            assert!((baseline_component - changed_component).abs() < 1.0e-12);
        }
        assert_eq!(baseline.apparent_magnitude_g, changed.apparent_magnitude_g);
        assert_eq!(baseline.bp_rp_color_index, changed.bp_rp_color_index);
    }
}

#[test]
fn generated_positions_stay_outside_the_spherical_boundary_and_gap() {
    let generated = generate_starfield(733, settings(512)).expect("valid starfield settings");

    for star in &generated.synthetic_stars {
        assert!(
            generated
                .settings
                .bounds
                .accepts_background_position(star.position_m)
        );
        assert!(
            generated
                .settings
                .background_distance_from_origin_m
                .contains(star.position_m.distance_from_origin_m().unwrap())
        );
    }
    assert!(generated.validate().is_ok());
}

#[test]
fn fixed_radial_ranges_remain_valid_after_direction_projection() {
    let mut fixed = settings(16);
    fixed.origin_distance_from_sol_m = StarfieldDistanceRangeM::new(1.0e15, 1.0e15);
    fixed.background_distance_from_origin_m = StarfieldDistanceRangeM::new(120.0, 120.0);

    let generated = generate_starfield(199, fixed).expect("fixed radial ranges remain valid");
    assert!(generated.validate().is_ok());
}

#[test]
fn settings_reject_a_background_distance_range_inside_the_playable_sphere() {
    let mut invalid_settings = settings(1);
    invalid_settings.background_distance_from_origin_m = StarfieldDistanceRangeM::new(100.0, 200.0);

    assert_eq!(
        invalid_settings.validate(),
        Err(StarfieldSettingsError::BackgroundDistanceInsidePlayableBoundary)
    );
}

#[test]
fn settings_reject_unbounded_population_counts_before_allocation() {
    let invalid_settings = settings(MAX_STARFIELD_SOURCE_COUNT + 1);

    assert!(matches!(
        invalid_settings.validate(),
        Err(StarfieldSettingsError::SourceCountExceedsLimit { .. })
    ));
}
