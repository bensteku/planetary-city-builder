use super::*;

#[test]
fn generated_planet_assessment_keeps_family_stability_and_flux_coverage_separate() {
    let system_id = SystemId(70);
    let config = GenerationConfig {
        overrides: GenerationOverrides {
            star_count: Some(CountRange::new(1, 1)),
            planet_count: Some(CountRange::new(1, 1)),
            planet_orbit_radius_m: Some(ValueRange::new(
                0.8 * planetary_city_builder::universe::ASTRONOMICAL_UNIT_M,
                1.2 * planetary_city_builder::universe::ASTRONOMICAL_UNIT_M,
            )),
            planet_eccentricity: Some(ValueRange::new(0.2, 0.2)),
            ..GenerationOverrides::default()
        },
        ..GenerationConfig::default()
    };
    let system = generate_system(system_id, 71, &config).expect("habitability test system");
    let planets: Vec<_> = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .collect();
    assert_eq!(
        system.habitability_screen.algorithm_version,
        HABITABILITY_SCREEN_ALGORITHM_VERSION
    );
    assert_eq!(system.habitability_screen.families.len(), 1);
    assert_eq!(
        system.habitability_screen.planet_assessments.len(),
        planets.len()
    );

    let assessment = system.habitability_screen.planet_assessments[0];
    assert_eq!(assessment.planet_id, planets[0].id);
    assert!(assessment.stable_family_orbit);
    let coverage = assessment
        .orbit_flux_coverage
        .expect("stable orbit has coverage");
    assert!((0.0..=1.0).contains(&coverage));
    assert!(coverage > 0.0);
    assert_eq!(
        assessment.family_id,
        OrbitalFamilyId::Circumstellar {
            host: BodyId::star(system_id)
        }
    );
}

#[test]
fn no_planet_system_still_receives_family_screens() {
    let config = with_overrides(GenerationOverrides {
        star_count: Some(CountRange::new(1, 1)),
        planet_count: Some(CountRange::new(0, 0)),
        ..Default::default()
    });
    let system = generate_system(SystemId(72), 73, &config).expect("star-only system");

    assert_eq!(system.bodies.len(), 1);
    assert_eq!(system.habitability_screen.families.len(), 1);
    assert!(system.habitability_screen.planet_assessments.is_empty());
}

#[test]
fn snapshot_version_three_is_explicitly_rejected_even_without_a_screen_field() {
    let snapshot = GeneratedSystemSnapshot::from_system(generated(42))
        .expect("current generated-system snapshot");
    assert_eq!(
        snapshot.schema_version,
        GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION
    );
    let mut previous_schema = serde_json::to_value(snapshot).expect("snapshot JSON value");
    previous_schema["schema_version"] = serde_json::json!(3);
    previous_schema["system"]
        .as_object_mut()
        .expect("system object")
        .remove("habitability_screen");
    let previous_json = serde_json::to_string(&previous_schema).expect("legacy snapshot JSON");

    assert!(matches!(
        GeneratedSystemSnapshot::from_json(&previous_json),
        Err(GeneratedSystemSnapshotError::UnsupportedSchemaVersion(3))
    ));
}
