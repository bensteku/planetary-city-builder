use bevy::prelude::World;
use planetary_city_builder::universe::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, EARTH_RADIUS_M, GeneratedSystemMetadata,
    GeneratedSystemSnapshot, GenerationConfig, GenerationConfigError, GenerationOverrides,
    InstallError, MAX_MINOR_MOONS_PER_PLANET, MAX_MOONS_PER_PLANET, MAX_MOONS_PER_SYSTEM,
    MAX_PLANETS, MIN_PLANET_SPACING_RATIO, MOON_SPACING_RATIO, MajorMoonGenerationSettings,
    MinorMoonGenerationSettings, SystemId, ValueRange, format_system_summary, generate_system,
    install_generated_system,
};

fn generated(seed: u64) -> planetary_city_builder::universe::GeneratedSystem {
    generate_system(SystemId(1), seed, &GenerationConfig::default()).expect("default config")
}

fn with_overrides(overrides: GenerationOverrides) -> GenerationConfig {
    GenerationConfig {
        overrides,
        ..GenerationConfig::default()
    }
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
fn host_mass_budgets_are_applied_to_rocky_and_gas_giant_planets() {
    let major_moons = MajorMoonGenerationSettings {
        rocky_host_occurrence_probability: 1.0,
        gas_giant_host_occurrence_probability: 1.0,
        rocky_mass_budget_fraction: ValueRange::new(0.01, 0.01),
        gas_giant_mass_budget_fraction: ValueRange::new(1.0e-4, 1.0e-4),
        rocky_moon_mass_kg: ValueRange::new(1.0e22, 1.0e22),
        gas_giant_moon_mass_kg: ValueRange::new(1.0e22, 1.0e22),
        icy_moon_probability: 0.0,
        icy_density_kg_m3: ValueRange::new(1_000.0, 2_000.0),
        rocky_density_kg_m3: ValueRange::new(4_000.0, 4_000.0),
    };
    let config_for = |gas_giant: bool| GenerationConfig {
        overrides: GenerationOverrides {
            planet_count: Some(CountRange::new(1, 1)),
            gas_giant_probability: Some(if gas_giant { 1.0 } else { 0.0 }),
            major_moons: Some(major_moons),
            planet_orbit_radius_m: Some(ValueRange::new(10.0e11, 10.0e11)),
            rocky_planet_radius_m: Some(ValueRange::new(EARTH_RADIUS_M, EARTH_RADIUS_M)),
            rocky_planet_density_kg_m3: Some(ValueRange::new(5_500.0, 5_500.0)),
            gas_giant_radius_m: Some(ValueRange::new(
                10.0 * EARTH_RADIUS_M,
                10.0 * EARTH_RADIUS_M,
            )),
            gas_giant_density_kg_m3: Some(ValueRange::new(1_500.0, 1_500.0)),
            ..Default::default()
        },
        minor_moons: MinorMoonGenerationSettings {
            count_per_planet: CountRange::new(0, 0),
            ..Default::default()
        },
        ..GenerationConfig::default()
    };

    for gas_giant in [false, true] {
        let system = generate_system(
            SystemId(if gas_giant { 11 } else { 10 }),
            80,
            &config_for(gas_giant),
        )
        .expect("host budget fixture");
        let host = system
            .bodies
            .iter()
            .find(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
            .expect("one generated host");
        let population = host
            .major_moon_population
            .expect("generated host records its budget");
        let moons: Vec<_> = system
            .bodies
            .iter()
            .filter(|body| {
                body.parent == Some(host.id)
                    && matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
            })
            .collect();
        assert!(population.occurrence_passed);
        assert_eq!(population.generated_count as usize, moons.len());
        assert!(population.generated_mass_kg <= population.budget_kg);
        assert!(
            (population.generated_mass_kg + population.unused_mass_kg - population.budget_kg).abs()
                <= population.budget_kg.max(1.0) * 1.0e-12
        );
        let snapshot = GeneratedSystemSnapshot::from_system(system.clone())
            .expect("generated system snapshot");
        let decoded =
            GeneratedSystemSnapshot::from_json(&snapshot.to_json().expect("serialize snapshot"))
                .expect("round-trip snapshot");
        for (original, restored) in system.bodies.iter().zip(&decoded.system.bodies) {
            assert_eq!(restored.id, original.id);
            assert_eq!(
                restored.major_moon_population,
                original.major_moon_population
            );
        }
    }
}

#[test]
fn larger_gas_giant_mass_supports_more_moons_with_the_same_population_prior() {
    let major_moons = MajorMoonGenerationSettings {
        rocky_host_occurrence_probability: 0.0,
        gas_giant_host_occurrence_probability: 1.0,
        gas_giant_mass_budget_fraction: ValueRange::new(1.0e-4, 1.0e-4),
        gas_giant_moon_mass_kg: ValueRange::new(2.0e22, 2.0e22),
        ..MajorMoonGenerationSettings::default()
    };
    let make_config = |radius_m, density_kg_m3| GenerationConfig {
        overrides: GenerationOverrides {
            planet_count: Some(CountRange::new(1, 1)),
            gas_giant_probability: Some(1.0),
            gas_giant_radius_m: Some(ValueRange::new(radius_m, radius_m)),
            gas_giant_density_kg_m3: Some(ValueRange::new(density_kg_m3, density_kg_m3)),
            planet_orbit_radius_m: Some(ValueRange::new(1.0e12, 1.0e12)),
            major_moons: Some(major_moons),
            ..Default::default()
        },
        minor_moons: MinorMoonGenerationSettings {
            count_per_planet: CountRange::new(0, 0),
            ..Default::default()
        },
        ..Default::default()
    };
    let count = |system: &planetary_city_builder::universe::GeneratedSystem| {
        system
            .bodies
            .iter()
            .filter(|body| matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
            .count()
    };
    let smaller = generate_system(SystemId(12), 81, &make_config(5.0 * EARTH_RADIUS_M, 500.0))
        .expect("smaller giant");
    let larger = generate_system(
        SystemId(13),
        81,
        &make_config(14.0 * EARTH_RADIUS_M, 2_500.0),
    )
    .expect("larger giant");
    assert_eq!(count(&smaller), 0);
    assert_eq!(count(&larger), usize::from(MAX_MOONS_PER_PLANET));
}

#[test]
fn configured_planet_inclination_is_generated_for_planets() {
    let inclination_rad = 5.0_f64.to_radians();
    let config = GenerationConfig {
        overrides: GenerationOverrides {
            planet_inclination_rad: Some(ValueRange::new(inclination_rad, inclination_rad)),
            ..Default::default()
        },
        ..GenerationConfig::default()
    };
    let system = generate_system(SystemId(7), 42, &config).expect("configured inclination");

    for body in system
        .bodies
        .iter()
        .filter(|body| matches!(body.id.path, BodyPath::Planet { .. }))
    {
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
fn generated_records_obey_identity_hierarchy_and_physical_bounds() {
    let config = GenerationConfig::default();
    let settings = config.resolve().expect("default profile settings");
    assert_eq!(settings.planet_inclination_rad.min, 0.0);
    assert!((settings.planet_inclination_rad.max.to_degrees() - 2.0).abs() < 1.0e-12);
    let system = generated(42);
    let star = system
        .bodies
        .iter()
        .find(|body| body.id == BodyId::star(system.id))
        .expect("primary star exists");
    assert_eq!(star.id, BodyId::star(system.id));
    assert_eq!(star.kind, BodyKind::Star);
    assert_eq!(star.parent, None);
    assert_eq!(star.parent_frame.is_some(), star.orbit.is_some());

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
        (usize::from(settings.planet_count.min)..=usize::from(settings.planet_count.max))
            .contains(&planets.len())
    );
    assert!(planets.len() <= usize::from(MAX_PLANETS));
    assert!(moons.len() <= usize::from(MAX_MOONS_PER_SYSTEM));

    let total_star_mass_kg: f64 = system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::Star)
        .map(|body| body.mass_kg)
        .sum();
    for (body_index, body) in system.bodies.iter().enumerate() {
        assert!(body.mass_kg.is_finite() && body.mass_kg > 0.0);
        assert!(body.radius_m.is_finite() && body.radius_m > 0.0);
        assert!(body.spin.is_valid());
        if body.kind == BodyKind::Star && body.parent.is_none() && body.parent_frame.is_none() {
            assert_eq!(body.orbit, None);
            continue;
        }
        let orbit = body.orbit.expect("non-star body has an orbit");
        assert!(orbit.semi_major_axis_m.is_finite() && orbit.semi_major_axis_m > 0.0);
        assert_ne!(body.parent.is_some(), body.parent_frame.is_some());
        let period_s = if let Some(parent_id) = body.parent {
            let parent_index = system
                .bodies
                .iter()
                .position(|parent| parent.id == parent_id)
                .expect("body parent exists");
            assert!(parent_index < body_index, "parents precede children");
            orbit.period_s(system.bodies[parent_index].mass_kg, body.mass_kg)
        } else {
            let frame_id = body.parent_frame.expect("body has an orbital frame");
            let frame = system
                .frames
                .iter()
                .find(|frame| frame.id == frame_id)
                .expect("orbital frame parent exists");
            orbit.period_with_total_mass_s(frame.mass_kg)
        };
        assert!(period_s.is_finite() && period_s > 0.0);

        let density_kg_m3 =
            body.mass_kg / ((4.0 / 3.0) * std::f64::consts::PI * body.radius_m.powi(3));

        match body.id.path {
            BodyPath::Planet { index } => {
                assert!(body.parent == Some(star.id) || body.parent_frame.is_some());
                assert_eq!(body.id, BodyId::planet(system.id, index));
                assert!(settings.planet_eccentricity.contains(orbit.eccentricity));
                assert!(
                    settings
                        .planet_inclination_rad
                        .contains(orbit.inclination_rad)
                );
                let radius_range = match body.kind {
                    BodyKind::RockyPlanet => settings.rocky_planet_radius_m,
                    BodyKind::GasGiant => settings.gas_giant_radius_m,
                    _ => panic!("planet path has a non-planet kind"),
                };
                assert!(radius_range.contains(body.radius_m));
                let density_range = if body.kind == BodyKind::RockyPlanet {
                    settings.rocky_planet_density_kg_m3
                } else {
                    settings.gas_giant_density_kg_m3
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
                let planet_orbit = parent.orbit.expect("moon host has a stellar orbit");
                assert_eq!(
                    parent.id.path,
                    BodyPath::Planet {
                        index: planet_index
                    }
                );
                assert!((0.08 * EARTH_RADIUS_M..=0.5 * EARTH_RADIUS_M).contains(&body.radius_m));
                let density_range = if body.kind == BodyKind::IcyMoon {
                    settings.major_moons.icy_density_kg_m3
                } else {
                    settings.major_moons.rocky_density_kg_m3
                };
                assert!(density_range.contains(density_kg_m3));
                let mass_range = if parent.kind == BodyKind::GasGiant {
                    settings.major_moons.gas_giant_moon_mass_kg
                } else {
                    settings.major_moons.rocky_moon_mass_kg
                };
                assert!(mass_range.contains(body.mass_kg));
                assert!(settings.moon_eccentricity.contains(orbit.eccentricity));
                let [orbit_x, orbit_y, orbit_z] = orbital_plane_normal(orbit);
                let [spin_x, spin_y, spin_z] = parent.spin.pole_system;
                let spin_alignment = orbit_x * spin_x + orbit_y * spin_y + orbit_z * spin_z;
                assert!(
                    spin_alignment > 0.99,
                    "moon orbit is not near the host equator"
                );
                let hill_radius_m = planet_orbit.semi_major_axis_m
                    * (1.0 - planet_orbit.eccentricity)
                    * (parent.mass_kg / (3.0 * total_star_mass_kg)).cbrt();
                assert!(
                    orbit.semi_major_axis_m * (1.0 - orbit.eccentricity) >= 2.5 * parent.radius_m
                );
                assert!(
                    orbit.semi_major_axis_m * (1.0 + orbit.eccentricity) <= 0.3 * hill_radius_m
                );
            }
            BodyPath::MinorMoon {
                planet_index,
                minor_index,
            } => {
                assert_eq!(
                    body.id,
                    BodyId::minor_moon(system.id, planet_index, minor_index)
                );
                assert_eq!(body.kind, BodyKind::MinorMoon);
                let parent = system
                    .bodies
                    .iter()
                    .find(|parent| Some(parent.id) == body.parent)
                    .expect("minor moon host exists");
                assert_eq!(
                    parent.id.path,
                    BodyPath::Planet {
                        index: planet_index
                    }
                );
                assert!(settings.minor_moons.radius_m.contains(body.radius_m));
                assert!(settings.minor_moons.density_kg_m3.contains(density_kg_m3));
                assert!(body.minor_body_shape.is_some_and(|shape| shape.is_valid()));
                assert!(
                    settings
                        .minor_moons
                        .cold_eccentricity
                        .contains(orbit.eccentricity)
                        || settings
                            .minor_moons
                            .high_eccentricity
                            .contains(orbit.eccentricity)
                );
            }
            BodyPath::Star => assert_eq!(body.kind, BodyKind::Star),
            BodyPath::StarCompanion { .. } => {
                assert_eq!(body.kind, BodyKind::Star);
                assert!(body.parent_frame.is_some());
            }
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
        let population = planet
            .major_moon_population
            .expect("generated planet has a major-moon population record");
        assert!(population.is_valid());
        assert_eq!(population.generated_count as usize, moons.len());
        assert!(
            (population.generated_mass_kg + population.unused_mass_kg - population.budget_kg).abs()
                <= population.budget_kg.max(1.0) * 1.0e-12
        );
        for adjacent in moons.windows(2) {
            let inner = adjacent[0].orbit.unwrap();
            let outer = adjacent[1].orbit.unwrap();
            let inner_apoapsis = inner.semi_major_axis_m * (1.0 + inner.eccentricity);
            let outer_periapsis = outer.semi_major_axis_m * (1.0 - outer.eccentricity);
            assert!(outer_periapsis / inner_apoapsis >= MOON_SPACING_RATIO);
            let mutual_hill_radius =
                ((adjacent[0].mass_kg + adjacent[1].mass_kg) / (3.0 * planet.mass_kg)).cbrt()
                    * (inner.semi_major_axis_m + outer.semi_major_axis_m)
                    * 0.5;
            assert!(outer.semi_major_axis_m - inner.semi_major_axis_m >= 3.0 * mutual_hill_radius);
        }
    }

    assert!(
        system
            .bodies
            .iter()
            .filter(|body| matches!(body.id.path, BodyPath::Planet { .. }))
            .all(|planet| planet.orbit.unwrap().semi_major_axis_m
                >= settings.planet_orbit_radius_m.min
                && planet.orbit.unwrap().semi_major_axis_m <= settings.planet_orbit_radius_m.max)
    );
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
    let expected = include_str!("fixtures/system_seed_42.txt").replace("\r\n", "\n");
    assert_eq!(actual, expected);
}

fn orbital_plane_normal(orbit: planetary_city_builder::universe::OrbitElements) -> [f64; 3] {
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    [
        sin_inclination * sin_node,
        -sin_inclination * cos_node,
        cos_inclination,
    ]
}
