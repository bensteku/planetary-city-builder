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
        assert_habitability_screen_round_trip(
            &system.habitability_screen,
            &decoded.system.habitability_screen,
        );
        for (original, restored) in system.bodies.iter().zip(&decoded.system.bodies) {
            assert_eq!(restored.id, original.id);
            assert_eq!(
                restored.major_moon_population,
                original.major_moon_population
            );
        }
    }
}

use super::*;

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
