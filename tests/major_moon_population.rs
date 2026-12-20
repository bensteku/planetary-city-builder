use planetary_city_builder::universe::{
    BodyKind, CountRange, EARTH_RADIUS_M, GenerationConfig, GenerationOverrides,
    MajorMoonGenerationSettings, MinorMoonGenerationSettings, SystemId, ValueRange,
    generate_system,
};

#[test]
fn giant_budget_prior_favors_a_few_moons_and_keeps_high_counts_rare() {
    const SAMPLE_COUNT: u64 = 256;
    let major_moons = MajorMoonGenerationSettings {
        rocky_host_occurrence_probability: 0.0,
        gas_giant_host_occurrence_probability: 0.9,
        gas_giant_mass_budget_fraction: ValueRange::new(2.0e-5, 4.0e-4),
        gas_giant_moon_mass_kg: ValueRange::new(4.0e21, 1.5e23),
        ..MajorMoonGenerationSettings::default()
    };
    let config = GenerationConfig {
        overrides: GenerationOverrides {
            star_count: Some(CountRange::new(1, 1)),
            planet_count: Some(CountRange::new(1, 1)),
            gas_giant_probability: Some(1.0),
            gas_giant_radius_m: Some(ValueRange::new(
                11.0 * EARTH_RADIUS_M,
                11.0 * EARTH_RADIUS_M,
            )),
            gas_giant_density_kg_m3: Some(ValueRange::new(1_300.0, 1_300.0)),
            planet_orbit_radius_m: Some(ValueRange::new(5.0e11, 5.0e11)),
            ring_system_probability: Some(0.0),
            major_moons: Some(major_moons),
            ..GenerationOverrides::default()
        },
        minor_moons: MinorMoonGenerationSettings {
            count_per_planet: CountRange::new(0, 0),
            ..MinorMoonGenerationSettings::default()
        },
        ..GenerationConfig::default()
    };

    let mut population_histogram = [0_u32; 9];
    for seed in 0..SAMPLE_COUNT {
        let system = generate_system(SystemId(seed), seed, &config).expect("fixed giant system");
        let host = system
            .bodies
            .iter()
            .find(|body| body.kind == BodyKind::GasGiant)
            .expect("one gas giant");
        let population = host.major_moon_population.expect("host budget outcome");
        population_histogram[usize::from(population.generated_count)] += 1;
        assert!(population.is_valid());
    }

    let generated = population_histogram[1..].iter().sum::<u32>();
    let low_single_digits = population_histogram[1..=4].iter().sum::<u32>();
    let high_counts = population_histogram[7..=8].iter().sum::<u32>();
    assert!(
        generated as f64 / SAMPLE_COUNT as f64 >= 0.80,
        "population histogram: {population_histogram:?}"
    );
    assert!(
        low_single_digits as f64 / SAMPLE_COUNT as f64 >= 0.50,
        "population histogram: {population_histogram:?}"
    );
    assert!(
        high_counts as f64 / SAMPLE_COUNT as f64 <= 0.20,
        "population histogram: {population_histogram:?}"
    );
}
