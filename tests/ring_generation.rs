use planetary_city_builder::universe::{
    BodyKind, CountRange, GenerationConfig, GenerationOverrides, MajorMoonGenerationSettings,
    RingGenerationOutcome, RingSystemProfile, SystemId, generate_system,
};

fn config(overrides: GenerationOverrides) -> GenerationConfig {
    GenerationConfig {
        overrides,
        ..GenerationConfig::default()
    }
}

fn generated(
    seed: u64,
    config: &GenerationConfig,
) -> planetary_city_builder::universe::GeneratedSystem {
    generate_system(SystemId(1), seed, config).expect("valid ring-generation fixture")
}

fn profile(outcome: &RingGenerationOutcome) -> Option<&RingSystemProfile> {
    match outcome {
        RingGenerationOutcome::Generated { profile, .. } => Some(profile),
        _ => None,
    }
}

#[test]
fn ring_profiles_repeat_for_the_same_seed_and_config() {
    let config = config(GenerationOverrides {
        ring_system_probability: Some(1.0),
        ..GenerationOverrides::default()
    });

    assert_eq!(generated(42, &config), generated(42, &config));
}

#[test]
fn occurrence_setting_applies_only_to_gas_giants_and_can_be_overridden() {
    let config = config(GenerationOverrides {
        ring_system_probability: Some(1.0),
        ..GenerationOverrides::default()
    });
    let system = generated(42, &config);

    for body in &system.bodies {
        if body.kind == BodyKind::GasGiant {
            let outcome = body.ring_generation.as_ref().expect("gas giant outcome");
            assert!(matches!(
                outcome,
                RingGenerationOutcome::Generated { .. }
                    | RingGenerationOutcome::NoStableRegion { .. }
            ));
        } else {
            assert!(body.ring_generation.is_none());
        }
    }
}

#[test]
fn startup_selector_forces_the_innermost_gas_giant_even_at_zero_frequency() {
    let config = config(GenerationOverrides {
        ring_system_probability: Some(0.0),
        force_innermost_gas_giant_ring: true,
        ..GenerationOverrides::default()
    });
    let system = generated(42, &config);
    let innermost = system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::GasGiant)
        .min_by(|left, right| {
            left.orbit
                .expect("generated planet orbit")
                .semi_major_axis_m
                .total_cmp(
                    &right
                        .orbit
                        .expect("generated planet orbit")
                        .semi_major_axis_m,
                )
        })
        .expect("seed 42 contains gas giants");

    assert!(matches!(
        innermost.ring_generation.as_ref(),
        Some(RingGenerationOutcome::Generated { forced: true, .. })
    ));
    assert!(
        system
            .bodies
            .iter()
            .filter(|body| body.kind != BodyKind::GasGiant)
            .all(|body| { body.ring_generation.is_none() })
    );
    assert!(
        system
            .bodies
            .iter()
            .filter(|body| { body.kind == BodyKind::GasGiant && body.id != innermost.id })
            .all(|body| matches!(
                body.ring_generation.as_ref(),
                Some(RingGenerationOutcome::NoOccurrence { .. })
            ))
    );
}

#[test]
fn forced_selector_rejects_a_system_without_gas_giants() {
    let config = config(GenerationOverrides {
        planet_count: Some(CountRange::new(1, 1)),
        gas_giant_probability: Some(0.0),
        force_innermost_gas_giant_ring: true,
        ..GenerationOverrides::default()
    });

    assert!(matches!(
        generate_system(SystemId(1), 42, &config),
        Err(planetary_city_builder::universe::GenerationError::MissingForcedRingHost)
    ));
}

#[test]
fn ring_occurrence_probability_is_validated() {
    let config = config(GenerationOverrides {
        ring_system_probability: Some(1.01),
        ..GenerationOverrides::default()
    });

    assert!(matches!(
        config.validate(),
        Err(
            planetary_city_builder::universe::GenerationConfigError::InvalidProbability {
                name: "ring system"
            }
        )
    ));
}

#[test]
fn generated_radii_and_angular_rate_obey_the_profile_constraints() {
    let config = config(GenerationOverrides {
        ring_system_probability: Some(1.0),
        ..GenerationOverrides::default()
    });
    let system = generated(42, &config);
    let total_stellar_mass_kg = system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::Star)
        .map(|body| body.mass_kg)
        .sum::<f64>();
    let mut profile_count = 0;

    for body in system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::GasGiant)
    {
        let Some(profile) = body.ring_generation.as_ref().and_then(profile) else {
            continue;
        };
        profile_count += 1;
        assert!(profile.inner_radius_m > body.radius_m);
        assert!(profile.outer_radius_m > profile.inner_radius_m);
        assert!(profile.outer_radius_m <= profile.stable_outer_bound_m);
        assert!(profile.stable_outer_bound_m <= 0.3 * profile.hill_radius_m);
        assert!(profile.outer_radius_m <= 2.0 * profile.roche_radius_m);
        let host_density_kg_m3 =
            body.mass_kg / ((4.0 / 3.0) * std::f64::consts::PI * body.radius_m.powi(3));
        let expected_roche_radius_m =
            2.44 * body.radius_m * (host_density_kg_m3 / profile.material_density_kg_m3).cbrt();
        let orbit = body.orbit.expect("generated gas giant orbit");
        let expected_hill_radius_m = orbit.semi_major_axis_m
            * (1.0 - orbit.eccentricity)
            * (body.mass_kg / (3.0 * total_stellar_mass_kg)).cbrt();
        assert!(
            (profile.roche_radius_m - expected_roche_radius_m).abs() / expected_roche_radius_m
                < 1e-12
        );
        assert!(
            (profile.hill_radius_m - expected_hill_radius_m).abs() / expected_hill_radius_m < 1e-12
        );
        let reference_radius_m = (profile.inner_radius_m * profile.outer_radius_m).sqrt();
        let expected_rate = (planetary_city_builder::universe::GRAVITATIONAL_CONSTANT
            * body.mass_kg
            / reference_radius_m.powi(3))
        .sqrt();
        assert!(
            (profile.reference_mean_motion_rad_s - expected_rate).abs() / expected_rate < 1e-12
        );
        assert!(profile.gaps.iter().all(|gap| {
            (0.0..=1.0).contains(&gap.inner_fraction)
                && (0.0..=1.0).contains(&gap.outer_fraction)
                && gap.outer_fraction > gap.inner_fraction
        }));
    }

    assert!(profile_count > 0);
}

#[test]
fn global_default_occurrence_rate_is_applied_per_gas_giant() {
    const SYSTEM_COUNT: u64 = 200;
    let config = config(GenerationOverrides {
        planet_count: Some(CountRange::new(4, 4)),
        major_moons: Some(MajorMoonGenerationSettings {
            rocky_host_occurrence_probability: 0.0,
            gas_giant_host_occurrence_probability: 0.0,
            ..MajorMoonGenerationSettings::default()
        }),
        gas_giant_probability: Some(1.0),
        ..GenerationOverrides::default()
    });
    let mut total_draws = 0;
    let mut selected = 0;
    let mut seen_materials = [false; 3];
    let mut seen_gap_counts = [false; 5];
    let mut first_color = None;
    let mut saw_color_variation = false;

    for seed in 0..SYSTEM_COUNT {
        for body in generated(seed, &config)
            .bodies
            .into_iter()
            .filter(|body| body.kind == BodyKind::GasGiant)
        {
            let outcome = body.ring_generation.expect("gas giant outcome");
            let (draw, selected_for_rings) = match outcome {
                RingGenerationOutcome::NoOccurrence {
                    occurrence_draw, ..
                } => (occurrence_draw, false),
                RingGenerationOutcome::NoStableRegion {
                    occurrence_draw: Some(draw),
                    ..
                } => (draw, true),
                RingGenerationOutcome::Generated {
                    occurrence_draw: Some(draw),
                    profile,
                    ..
                } => {
                    match profile.material {
                        planetary_city_builder::universe::RingMaterial::WaterIce => {
                            seen_materials[0] = true;
                        }
                        planetary_city_builder::universe::RingMaterial::SilicateRock => {
                            seen_materials[1] = true;
                        }
                        planetary_city_builder::universe::RingMaterial::DustyMix => {
                            seen_materials[2] = true;
                        }
                    }
                    seen_gap_counts[profile.gaps.len()] = true;
                    if let Some(first_color) = first_color {
                        saw_color_variation |= first_color != profile.color_srgb;
                    } else {
                        first_color = Some(profile.color_srgb);
                    }
                    (draw, true)
                }
                other => panic!("unexpected unforced ring outcome: {other:?}"),
            };
            total_draws += 1;
            selected += u64::from(selected_for_rings);
            assert_eq!(selected_for_rings, draw < 0.35);
        }
    }

    let measured_rate = selected as f64 / total_draws as f64;
    assert!(
        (0.30..=0.40).contains(&measured_rate),
        "observed {measured_rate}"
    );
    assert!(seen_materials.into_iter().filter(|seen| *seen).count() >= 2);
    assert!(seen_gap_counts.into_iter().filter(|seen| *seen).count() >= 2);
    assert!(saw_color_variation);
}
