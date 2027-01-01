use super::super::super::model::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyRecord, GenerationConfig, OrbitElements,
    OrbitalFamilyId, OrbitalFrameId, OrbitalFrameRecord, ResolvedGenerationConfig,
    SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M, SpinState, SystemId, ValueRange,
};
use super::{choose_planet_orbit_parent, enumerate_orbit_families};

fn orbit(semi_major_axis_m: f64, eccentricity: f64) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m,
        eccentricity,
        inclination_rad: 0.0,
        longitude_ascending_node_rad: 0.0,
        argument_of_periapsis_rad: 0.0,
        mean_anomaly_at_epoch_rad: 0.0,
        mean_motion_override_rad_s: None,
    }
}

fn star(
    system: SystemId,
    index: u8,
    parent_frame: Option<OrbitalFrameId>,
    orbit: Option<OrbitElements>,
) -> BodyRecord {
    let id = if index == 0 {
        BodyId::star(system)
    } else {
        BodyId::star_companion(system, index)
    };
    BodyRecord {
        id,
        name: id.to_string(),
        parent: None,
        parent_frame,
        kind: BodyKind::Star,
        mass_kg: SOLAR_MASS_KG,
        radius_m: SOLAR_RADIUS_M,
        luminosity_w: Some(SOLAR_LUMINOSITY_W),
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin: SpinState::default(),
        spin_is_override: false,
        accretion_disk: None,
        orbit,
        orbit_is_override: false,
        minor_body_shape: None,
        minor_moon_properties: None,
        ring_generation: None,
        major_moon_population: None,
    }
}

fn frame(
    system: SystemId,
    index: u8,
    parent_frame: Option<OrbitalFrameId>,
    mass_kg: f64,
    relative_orbit: Option<OrbitElements>,
    orbit: Option<OrbitElements>,
) -> OrbitalFrameRecord {
    OrbitalFrameRecord {
        id: OrbitalFrameId { system, index },
        parent_frame,
        mass_kg,
        relative_orbit,
        relative_orbit_is_override: false,
        orbit,
        orbit_is_override: false,
    }
}

fn settings(planet_orbit_radius_m: ValueRange) -> ResolvedGenerationConfig {
    let mut resolved = GenerationConfig::default().resolve().unwrap();
    resolved.planet_orbit_radius_m = planet_orbit_radius_m;
    resolved
}

fn binary_fixture() -> (Vec<BodyRecord>, Vec<OrbitalFrameRecord>, OrbitalFrameId) {
    let system = SystemId(31);
    let root = OrbitalFrameId { system, index: 0 };
    let stars = vec![
        star(
            system,
            0,
            Some(root),
            Some(orbit(5.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
        star(
            system,
            1,
            Some(root),
            Some(orbit(5.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
    ];
    let frames = vec![frame(
        system,
        0,
        None,
        2.0 * SOLAR_MASS_KG,
        Some(orbit(10.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        None,
    )];
    (stars, frames, root)
}

fn triple_fixture() -> (
    Vec<BodyRecord>,
    Vec<OrbitalFrameRecord>,
    OrbitalFrameId,
    OrbitalFrameId,
) {
    let system = SystemId(32);
    let root = OrbitalFrameId { system, index: 0 };
    let inner = OrbitalFrameId { system, index: 1 };
    let stars = vec![
        star(
            system,
            0,
            Some(inner),
            Some(orbit(5.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
        star(
            system,
            1,
            Some(inner),
            Some(orbit(5.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
        star(
            system,
            2,
            Some(root),
            Some(orbit(100.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
    ];
    let frames = vec![
        frame(
            system,
            0,
            None,
            3.0 * SOLAR_MASS_KG,
            Some(orbit(150.0 * ASTRONOMICAL_UNIT_M, 0.0)),
            None,
        ),
        frame(
            system,
            1,
            Some(root),
            2.0 * SOLAR_MASS_KG,
            Some(orbit(10.0 * ASTRONOMICAL_UNIT_M, 0.0)),
            Some(orbit(50.0 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
    ];
    (stars, frames, inner, root)
}

#[test]
fn single_star_family_and_planet_parent_preserve_the_existing_range_and_capacity() {
    let system = SystemId(30);
    let stars = vec![star(system, 0, None, None)];
    let resolved = GenerationConfig::default().resolve().unwrap();
    let families = enumerate_orbit_families(1, &stars, &[], None, &resolved);
    assert_eq!(families.len(), 1);
    assert_eq!(
        families[0].family_id,
        OrbitalFamilyId::Circumstellar { host: stars[0].id }
    );
    assert_eq!(families[0].radius_range_m, resolved.planet_orbit_radius_m);
    assert_eq!(families[0].maximum_planet_count, resolved.planet_count.max);

    let chosen = choose_planet_orbit_parent(42, 1, &stars, &[], None, &resolved).unwrap();
    assert_eq!(chosen.family_id, families[0].family_id);
    assert_eq!(chosen.radius_range_m, families[0].radius_range_m);
    assert_eq!(
        chosen.maximum_planet_count,
        families[0].maximum_planet_count
    );
}

#[test]
fn compact_object_disk_clearance_includes_the_largest_supported_planet_radius() {
    let system = SystemId(33);
    let mut central = star(system, 0, None, None);
    central.kind = BodyKind::NeutronStar;
    central.accretion_disk = Some(super::super::super::model::AccretionDiskState {
        source: super::super::super::model::AccretionDiskSource::FallbackDebris,
        pole_system: [0.0, 0.0, 1.0],
        inner_radius_m: 10_000.0,
        outer_radius_m: 2.0e8,
        bolometric_luminosity_w: 1.0e30,
    });
    let mut resolved = settings(ValueRange::new(1.0, 1.0e12));
    resolved.gas_giant_radius_m.max = 8.0e7;

    let family = enumerate_orbit_families(1, &[central], &[], None, &resolved)
        .into_iter()
        .next()
        .expect("disk leaves a configured stable planet region");
    let periapsis_m = family.radius_range_m.min * (1.0 - resolved.planet_eccentricity.max);
    let required_surface_clearance_m = 2.0e8 * resolved.accretion_disks.planet_clearance_multiplier
        + resolved.gas_giant_radius_m.max;

    assert!(periapsis_m >= required_surface_clearance_m);
}

#[test]
fn binary_enumeration_returns_both_stellar_families_and_its_barycentric_family() {
    let (stars, frames, root) = binary_fixture();
    let resolved = settings(ValueRange::new(
        0.3 * ASTRONOMICAL_UNIT_M,
        30.0 * ASTRONOMICAL_UNIT_M,
    ));
    let families = enumerate_orbit_families(2, &stars, &frames, Some(root), &resolved);

    assert_eq!(families.len(), 3);
    assert_eq!(
        families
            .iter()
            .map(|family| family.family_id)
            .collect::<Vec<_>>(),
        vec![
            OrbitalFamilyId::Circumbarycentric { frame: root },
            OrbitalFamilyId::Circumstellar { host: stars[0].id },
            OrbitalFamilyId::Circumstellar { host: stars[1].id },
        ]
    );
    let p_family = families[0];
    assert!(p_family.radius_range_m.min > 20.0 * ASTRONOMICAL_UNIT_M);
    assert_eq!(
        p_family.radius_range_m.max,
        resolved.planet_orbit_radius_m.max
    );

    let mut no_circumstellar_preference = resolved.clone();
    no_circumstellar_preference
        .planetary_orbits
        .circumstellar_probability = 0.0;
    let chosen = choose_planet_orbit_parent(
        42,
        2,
        &stars,
        &frames,
        Some(root),
        &no_circumstellar_preference,
    )
    .unwrap();
    assert_eq!(
        chosen.family_id,
        OrbitalFamilyId::Circumbarycentric { frame: root }
    );

    let mut circumstellar_only_preference = resolved;
    circumstellar_only_preference
        .planetary_orbits
        .circumstellar_probability = 1.0;
    for seed in 0..32 {
        let chosen = choose_planet_orbit_parent(
            seed,
            2,
            &stars,
            &frames,
            Some(root),
            &circumstellar_only_preference,
        )
        .unwrap();
        assert!(matches!(
            chosen.family_id,
            OrbitalFamilyId::Circumstellar { .. }
        ));
    }
}

#[test]
fn triple_enumeration_includes_both_barycenters_and_applies_the_outer_companion_limit() {
    let (stars, frames, inner, root) = triple_fixture();
    let resolved = settings(ValueRange::new(
        0.3 * ASTRONOMICAL_UNIT_M,
        600.0 * ASTRONOMICAL_UNIT_M,
    ));
    let families = enumerate_orbit_families(3, &stars, &frames, Some(inner), &resolved);

    assert_eq!(families.len(), 5);
    assert_eq!(
        families
            .iter()
            .map(|family| family.family_id)
            .collect::<Vec<_>>(),
        vec![
            OrbitalFamilyId::Circumbarycentric { frame: inner },
            OrbitalFamilyId::Circumbarycentric { frame: root },
            OrbitalFamilyId::Circumstellar { host: stars[0].id },
            OrbitalFamilyId::Circumstellar { host: stars[1].id },
            OrbitalFamilyId::Circumstellar { host: stars[2].id },
        ]
    );
    let inner_p_family = families[0];
    assert!(inner_p_family.radius_range_m.min < inner_p_family.radius_range_m.max);
    assert!(
        (39.0 * ASTRONOMICAL_UNIT_M..42.0 * ASTRONOMICAL_UNIT_M)
            .contains(&inner_p_family.radius_range_m.max)
    );
    assert_eq!(
        families[1].radius_range_m.max,
        resolved.planet_orbit_radius_m.max
    );

    let without_preference = enumerate_orbit_families(3, &stars, &frames, None, &resolved);
    assert_eq!(without_preference.len(), 5);
    assert_eq!(
        without_preference[0].family_id,
        OrbitalFamilyId::Circumbarycentric { frame: root }
    );
    assert_eq!(
        without_preference[1].family_id,
        OrbitalFamilyId::Circumbarycentric { frame: inner }
    );

    let mut close_outer_companion = frames.clone();
    close_outer_companion[0].relative_orbit = Some(orbit(20.0 * ASTRONOMICAL_UNIT_M, 0.0));
    let capped_families =
        enumerate_orbit_families(3, &stars, &close_outer_companion, Some(inner), &resolved);
    let inner_star_family = capped_families
        .iter()
        .find(|family| family.family_id == OrbitalFamilyId::Circumstellar { host: stars[0].id })
        .unwrap();
    assert!(
        (1.3 * ASTRONOMICAL_UNIT_M..1.5 * ASTRONOMICAL_UNIT_M)
            .contains(&inner_star_family.radius_range_m.max)
    );

    let mut no_circumstellar_preference = resolved;
    no_circumstellar_preference
        .planetary_orbits
        .circumstellar_probability = 0.0;
    let chosen = choose_planet_orbit_parent(
        42,
        3,
        &stars,
        &frames,
        Some(inner),
        &no_circumstellar_preference,
    )
    .unwrap();
    assert_eq!(
        chosen.family_id,
        OrbitalFamilyId::Circumbarycentric { frame: inner }
    );
}

#[test]
fn enumeration_and_selection_reject_nonintersecting_configured_and_stable_ranges() {
    let (stars, frames, root) = binary_fixture();
    let mut resolved = settings(ValueRange::new(
        0.1 * ASTRONOMICAL_UNIT_M,
        ASTRONOMICAL_UNIT_M,
    ));
    resolved.planetary_orbits.circumstellar_semi_major_axis_m =
        ValueRange::new(100.0 * ASTRONOMICAL_UNIT_M, 110.0 * ASTRONOMICAL_UNIT_M);

    assert!(enumerate_orbit_families(2, &stars, &frames, Some(root), &resolved).is_empty());
    assert!(matches!(
        choose_planet_orbit_parent(42, 2, &stars, &frames, Some(root), &resolved),
        Err(super::super::GenerationError::NoStablePlanetOrbitZone)
    ));
}
