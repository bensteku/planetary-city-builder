use bevy::prelude::World;
use planetary_city_builder::universe::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, GeneratedSystemMetadata, GenerationConfig,
    GenerationConfigError, InstallError, MAX_MOONS_PER_PLANET, MAX_MOONS_PER_SYSTEM, MAX_PLANETS,
    MIN_PLANET_SPACING_RATIO, MOON_SPACING_RATIO, SystemId, ValueRange, format_system_summary,
    generate_system, install_generated_system,
};

fn generated(seed: u64) -> planetary_city_builder::universe::GeneratedSystem {
    generate_system(SystemId(1), seed, &GenerationConfig::default()).expect("default config")
}

#[test]
fn same_seed_and_config_produce_identical_ordered_records() {
    assert_eq!(generated(42), generated(42));
}

#[test]
fn different_seed_changes_the_generated_model() {
    assert_ne!(generated(42).bodies, generated(43).bodies);
}

#[test]
fn configured_planet_inclination_is_generated_and_inherited_by_moons() {
    let inclination_rad = 5.0_f64.to_radians();
    let config = GenerationConfig {
        planet_inclination_rad: ValueRange::new(inclination_rad, inclination_rad),
        ..GenerationConfig::default()
    };
    let system = generate_system(SystemId(7), 42, &config).expect("configured inclination");

    for body in system.bodies.iter().filter(|body| body.orbit.is_some()) {
        let orbit = body.orbit.unwrap();
        assert_eq!(orbit.inclination_rad, inclination_rad);
    }
}

#[test]
fn default_generation_succeeds_within_bounds_for_many_seeds() {
    for seed in 0..128 {
        let system = generated(seed);
        assert_eq!(system.bodies[0].kind, BodyKind::Star);
        assert!(
            system.bodies.len() <= 1 + usize::from(MAX_PLANETS) + usize::from(MAX_MOONS_PER_SYSTEM)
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
fn generated_records_obey_identity_hierarchy_and_physical_bounds() {
    let config = GenerationConfig::default();
    assert_eq!(config.planet_inclination_rad.min, 0.0);
    assert!((config.planet_inclination_rad.max.to_degrees() - 2.0).abs() < 1.0e-12);
    let system = generated(42);
    let star = &system.bodies[0];
    assert_eq!(star.id, BodyId::star(system.id));
    assert_eq!(star.kind, BodyKind::Star);
    assert_eq!(star.parent, None);
    assert_eq!(star.orbit, None);

    let planets: Vec<_> = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .collect();
    let moons: Vec<_> = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .collect();
    assert!(
        (usize::from(config.planet_count.min)..=usize::from(config.planet_count.max))
            .contains(&planets.len())
    );
    assert!(
        (usize::from(config.moon_count.min)..=usize::from(config.moon_count.max))
            .contains(&moons.len())
    );
    assert!(planets.len() <= usize::from(MAX_PLANETS));
    assert!(moons.len() <= usize::from(MAX_MOONS_PER_SYSTEM));

    for (body_index, body) in system.bodies.iter().enumerate().skip(1) {
        assert!(body.mass_kg.is_finite() && body.mass_kg > 0.0);
        assert!(body.radius_m.is_finite() && body.radius_m > 0.0);
        let orbit = body.orbit.expect("non-star body has an orbit");
        assert!(orbit.semi_major_axis_m.is_finite() && orbit.semi_major_axis_m > 0.0);
        let parent = system
            .bodies
            .iter()
            .position(|parent| Some(parent.id) == body.parent)
            .expect("non-star body has a parent");
        assert!(
            parent < body_index,
            "parents precede children in canonical order"
        );
        let period_s = orbit.period_s(system.bodies[parent].mass_kg, body.mass_kg);
        assert!(period_s.is_finite() && period_s > 0.0);

        let density_kg_m3 =
            body.mass_kg / ((4.0 / 3.0) * std::f64::consts::PI * body.radius_m.powi(3));

        match body.id.path {
            BodyPath::Planet { index } => {
                assert_eq!(body.parent, Some(star.id));
                assert_eq!(body.id, BodyId::planet(system.id, index));
                assert!(config.planet_eccentricity.contains(orbit.eccentricity));
                assert!(
                    config
                        .planet_inclination_rad
                        .contains(orbit.inclination_rad)
                );
                let radius_range = match body.kind {
                    BodyKind::RockyPlanet => config.rocky_planet_radius_m,
                    BodyKind::GasGiant => config.gas_giant_radius_m,
                    _ => panic!("planet path has a non-planet kind"),
                };
                assert!(radius_range.contains(body.radius_m));
                let density_range = if body.kind == BodyKind::RockyPlanet {
                    config.rocky_planet_density_kg_m3
                } else {
                    config.gas_giant_density_kg_m3
                };
                assert!(density_range.contains(density_kg_m3));
            }
            BodyPath::Moon {
                planet_index,
                moon_index,
            } => {
                assert_eq!(body.id, BodyId::moon(system.id, planet_index, moon_index));
                let parent = system
                    .bodies
                    .iter()
                    .find(|parent| Some(parent.id) == body.parent)
                    .expect("moon parent exists");
                assert_eq!(
                    parent.id.path,
                    BodyPath::Planet {
                        index: planet_index
                    }
                );
                assert!(body.radius_m <= config.moon_radius_m.max);
                assert!(body.radius_m >= config.moon_radius_m.min);
                assert!(config.moon_density_kg_m3.contains(density_kg_m3));
                assert!(config.moon_eccentricity.contains(orbit.eccentricity));
                let planet_orbit = parent.orbit.unwrap();
                assert_eq!(orbit.inclination_rad, planet_orbit.inclination_rad);
                assert_eq!(
                    orbit.longitude_ascending_node_rad,
                    planet_orbit.longitude_ascending_node_rad
                );
                let hill_radius_m = planet_orbit.semi_major_axis_m
                    * (1.0 - planet_orbit.eccentricity)
                    * (parent.mass_kg / (3.0 * star.mass_kg)).cbrt();
                let inner_m = (2.5 * parent.radius_m).max(3.0 * config.moon_radius_m.max);
                assert!(orbit.semi_major_axis_m * (1.0 - orbit.eccentricity) >= inner_m);
                assert!(
                    orbit.semi_major_axis_m * (1.0 + orbit.eccentricity) <= 0.3 * hill_radius_m
                );
            }
            BodyPath::Star => panic!("system has one star"),
        }
    }

    for adjacent in planets.windows(2) {
        let inner = adjacent[0].orbit.unwrap();
        let outer = adjacent[1].orbit.unwrap();
        let inner_apoapsis = inner.semi_major_axis_m * (1.0 + inner.eccentricity);
        let outer_periapsis = outer.semi_major_axis_m * (1.0 - outer.eccentricity);
        assert!(outer_periapsis / inner_apoapsis >= MIN_PLANET_SPACING_RATIO);
    }
    for planet in planets {
        let moons: Vec<_> = system
            .bodies
            .iter()
            .filter(|moon| {
                matches!(moon.id.path, BodyPath::Moon { .. }) && moon.parent == Some(planet.id)
            })
            .collect();
        assert!(moons.len() <= usize::from(MAX_MOONS_PER_PLANET));
        for adjacent in moons.windows(2) {
            let inner = adjacent[0].orbit.unwrap();
            let outer = adjacent[1].orbit.unwrap();
            let inner_apoapsis = inner.semi_major_axis_m * (1.0 + inner.eccentricity);
            let outer_periapsis = outer.semi_major_axis_m * (1.0 - outer.eccentricity);
            assert!(outer_periapsis / inner_apoapsis >= MOON_SPACING_RATIO);
        }
    }

    assert!(
        system
            .bodies
            .iter()
            .filter(|body| matches!(body.id.path, BodyPath::Planet { .. }))
            .all(|planet| planet.orbit.unwrap().semi_major_axis_m
                >= config.planet_orbit_radius_m.min
                && planet.orbit.unwrap().semi_major_axis_m <= config.planet_orbit_radius_m.max)
    );
}

#[test]
fn invalid_or_unbounded_configurations_are_rejected_without_sampling_loops() {
    let empty_config = GenerationConfig {
        planet_count: CountRange::new(0, 0),
        moon_count: CountRange::new(0, 0),
        ..GenerationConfig::default()
    };
    let system = generate_system(SystemId(9), 12, &empty_config).expect("empty system config");
    assert_eq!(system.bodies.len(), 1);

    let moons_without_planets = GenerationConfig {
        planet_count: CountRange::new(0, 0),
        moon_count: CountRange::new(1, 1),
        ..GenerationConfig::default()
    };
    assert_eq!(
        moons_without_planets.validate(),
        Err(GenerationConfigError::PlanetsRequiredForMoons)
    );

    let too_many_planets = GenerationConfig {
        planet_count: CountRange::new(0, MAX_PLANETS + 1),
        ..GenerationConfig::default()
    };
    assert!(matches!(
        too_many_planets.validate(),
        Err(GenerationConfigError::CountExceedsLimit { .. })
    ));

    let nan_range = GenerationConfig {
        planet_orbit_radius_m: ValueRange::new(
            f64::NAN,
            GenerationConfig::default().planet_orbit_radius_m.max,
        ),
        ..GenerationConfig::default()
    };
    assert!(matches!(
        nan_range.validate(),
        Err(GenerationConfigError::InvalidValueRange { .. })
    ));

    let invalid_probability = GenerationConfig {
        gas_giant_probability: 1.01,
        ..GenerationConfig::default()
    };
    assert!(matches!(
        invalid_probability.validate(),
        Err(GenerationConfigError::InvalidProbability { .. })
    ));

    let parabolic_orbit = GenerationConfig {
        planet_eccentricity: ValueRange::new(0.0, 1.0),
        ..GenerationConfig::default()
    };
    assert!(matches!(
        parabolic_orbit.validate(),
        Err(GenerationConfigError::InvalidEccentricityRange { .. })
    ));

    let invalid_inclination = GenerationConfig {
        planet_inclination_rad: ValueRange::new(0.0, std::f64::consts::PI + 0.01),
        ..GenerationConfig::default()
    };
    assert_eq!(
        invalid_inclination.validate(),
        Err(GenerationConfigError::InvalidInclinationRange)
    );

    let narrow_planet_orbit = GenerationConfig {
        planet_orbit_radius_m: ValueRange::new(
            GenerationConfig::default().planet_orbit_radius_m.min,
            GenerationConfig::default().planet_orbit_radius_m.min * 1.01,
        ),
        ..GenerationConfig::default()
    };
    assert_eq!(
        narrow_planet_orbit.validate(),
        Err(GenerationConfigError::PlanetOrbitsCannotMeetSpacing)
    );

    let overflowed_planet_mass = GenerationConfig {
        gas_giant_radius_m: ValueRange::new(1.0e120, 1.0e120),
        gas_giant_probability: 1.0,
        ..GenerationConfig::default()
    };
    assert!(matches!(
        generate_system(SystemId(10), 42, &overflowed_planet_mass),
        Err(planetary_city_builder::universe::GenerationError::InvalidDerivedValue("planet mass"))
    ));
}

#[test]
fn ecs_install_keeps_domain_ids_separate_from_runtime_entities() {
    let system = generated(42);
    let expected: Vec<_> = system.bodies.iter().map(|body| body.id).collect();
    let mut world = World::new();
    let entities = install_generated_system(&mut world, system.clone()).expect("install system");

    assert_eq!(
        entities.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(world.resource::<GeneratedSystemMetadata>().seed, 42);
    for (body_id, entity) in entities {
        assert_eq!(world.get::<BodyRecord>(entity).unwrap().id, body_id);
    }

    assert_eq!(
        install_generated_system(&mut world, system),
        Err(InstallError::WorldAlreadyHasSystem {
            existing: SystemId(1),
            requested: SystemId(1),
        })
    );
}

#[test]
fn summary_is_stable_and_matches_the_golden_fixture() {
    let actual = format_system_summary(&generated(42));
    assert_eq!(actual, include_str!("fixtures/system_seed_42.txt"));
}
