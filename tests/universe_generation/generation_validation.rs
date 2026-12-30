use super::*;

#[test]
fn same_seed_and_config_produce_identical_ordered_records() {
    assert_eq!(generated(42), generated(42));
}

#[test]
fn different_seed_changes_the_generated_model() {
    assert_ne!(generated(42).bodies, generated(43).bodies);
}

#[test]
fn default_generation_succeeds_within_bounds_for_many_seeds() {
    for seed in 0..128 {
        let system = generated(seed);
        assert!(matches!(
            system.bodies[0].kind,
            BodyKind::Star
                | BodyKind::BrownDwarf
                | BodyKind::WhiteDwarf
                | BodyKind::NeutronStar
                | BodyKind::BlackHole
        ));
        assert!(
            system.bodies.len()
                <= usize::from(planetary_city_builder::universe::MAX_STARS)
                    + usize::from(MAX_PLANETS)
                    + usize::from(MAX_MOONS_PER_SYSTEM)
                    + usize::from(MAX_PLANETS) * usize::from(MAX_MINOR_MOONS_PER_PLANET)
        );
        assert!(
            system
                .bodies
                .iter()
                .all(|body| body.mass_kg.is_finite() && body.mass_kg > 0.0)
        );
    }
}

#[test]
fn invalid_or_unbounded_configurations_are_rejected_without_sampling_loops() {
    let empty_config = with_overrides(GenerationOverrides {
        star_count: Some(CountRange::new(1, 1)),
        planet_count: Some(CountRange::new(0, 0)),
        ..Default::default()
    });
    let system = generate_system(SystemId(9), 12, &empty_config).expect("empty system config");
    assert_eq!(system.bodies.len(), 1);

    let moons_without_planets = GenerationConfig {
        overrides: GenerationOverrides {
            planet_count: Some(CountRange::new(0, 0)),
            ..Default::default()
        },
        minor_moons: MinorMoonGenerationSettings {
            count_per_planet: CountRange::new(1, 1),
            ..Default::default()
        },
        ..GenerationConfig::default()
    };
    assert_eq!(
        moons_without_planets.validate(),
        Err(GenerationConfigError::PlanetsRequiredForMoons)
    );

    let too_many_planets = with_overrides(GenerationOverrides {
        planet_count: Some(CountRange::new(0, MAX_PLANETS + 1)),
        ..Default::default()
    });
    assert!(matches!(
        too_many_planets.validate(),
        Err(GenerationConfigError::CountExceedsLimit { .. })
    ));

    let nan_range = with_overrides(GenerationOverrides {
        planet_orbit_radius_m: Some(ValueRange::new(
            f64::NAN,
            GenerationConfig::default()
                .resolve()
                .expect("default config")
                .planet_orbit_radius_m
                .max,
        )),
        ..Default::default()
    });
    assert!(matches!(
        nan_range.validate(),
        Err(GenerationConfigError::InvalidValueRange { .. })
    ));

    let invalid_probability = with_overrides(GenerationOverrides {
        gas_giant_probability: Some(1.01),
        ..Default::default()
    });
    assert!(matches!(
        invalid_probability.validate(),
        Err(GenerationConfigError::InvalidProbability { .. })
    ));

    let parabolic_orbit = with_overrides(GenerationOverrides {
        planet_eccentricity: Some(ValueRange::new(0.0, 1.0)),
        ..Default::default()
    });
    assert!(matches!(
        parabolic_orbit.validate(),
        Err(GenerationConfigError::InvalidEccentricityRange { .. })
    ));

    let invalid_inclination = with_overrides(GenerationOverrides {
        planet_inclination_rad: Some(ValueRange::new(0.0, std::f64::consts::PI + 0.01)),
        ..Default::default()
    });
    assert_eq!(
        invalid_inclination.validate(),
        Err(GenerationConfigError::InvalidInclinationRange)
    );

    let minimum_planet_orbit = GenerationConfig::default()
        .resolve()
        .expect("default config")
        .planet_orbit_radius_m
        .min;
    let narrow_planet_orbit = with_overrides(GenerationOverrides {
        planet_orbit_radius_m: Some(ValueRange::new(
            minimum_planet_orbit,
            minimum_planet_orbit * 1.01,
        )),
        ..Default::default()
    });
    assert_eq!(
        narrow_planet_orbit.validate(),
        Err(GenerationConfigError::PlanetOrbitsCannotMeetSpacing)
    );

    let out_of_bounds_gas_giant_radius = with_overrides(GenerationOverrides {
        gas_giant_radius_m: Some(ValueRange::new(1.0e120, 1.0e120)),
        gas_giant_probability: Some(1.0),
        ..Default::default()
    });
    assert!(matches!(
        generate_system(SystemId(10), 42, &out_of_bounds_gas_giant_radius),
        Err(
            planetary_city_builder::universe::GenerationError::InvalidConfig(
                GenerationConfigError::InvalidValueRange {
                    name: "gas giant radius"
                }
            )
        )
    ));
}
