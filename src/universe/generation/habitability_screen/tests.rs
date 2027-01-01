use super::phase::{PhaseSnapshot, evaluate_phase_ensemble};
use super::*;
use crate::universe::OrbitalPosition;
use crate::universe::model::{
    ASTRONOMICAL_UNIT_M, BodyKind, CountRange, GenerationConfig, GenerationOverrides,
    HabitabilityCell, HabitabilityScreenSettings, OrbitElements, OrbitalFamilyScreen,
    OrbitalFrameId, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M, SystemId, ValueRange,
};

fn orbit(semi_major_axis_m: f64, argument_of_periapsis_rad: f64) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m,
        eccentricity: 0.0,
        inclination_rad: 0.0,
        longitude_ascending_node_rad: 0.0,
        argument_of_periapsis_rad,
        mean_anomaly_at_epoch_rad: 0.0,
        mean_motion_override_rad_s: None,
    }
}

fn star(
    id: BodyId,
    mass_kg: f64,
    radius_m: f64,
    parent_frame: Option<OrbitalFrameId>,
    orbit: Option<OrbitElements>,
) -> BodyRecord {
    BodyRecord {
        id,
        name: id.to_string(),
        parent: None,
        parent_frame,
        kind: BodyKind::Star,
        mass_kg,
        radius_m,
        luminosity_w: Some(SOLAR_LUMINOSITY_W),
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin: crate::universe::model::SpinState::default(),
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
    id: OrbitalFrameId,
    parent_frame: Option<OrbitalFrameId>,
    mass_kg: f64,
    relative_orbit: Option<OrbitElements>,
    orbit: Option<OrbitElements>,
) -> OrbitalFrameRecord {
    OrbitalFrameRecord {
        id,
        parent_frame,
        mass_kg,
        relative_orbit,
        relative_orbit_is_override: false,
        orbit,
        orbit_is_override: false,
    }
}

fn resolved_settings(
    planet_radius_au: (f64, f64),
    maximum_eccentricity: f64,
) -> ResolvedGenerationConfig {
    GenerationConfig {
        overrides: GenerationOverrides {
            planet_count: Some(CountRange::new(1, 1)),
            planet_orbit_radius_m: Some(ValueRange::new(
                planet_radius_au.0 * ASTRONOMICAL_UNIT_M,
                planet_radius_au.1 * ASTRONOMICAL_UNIT_M,
            )),
            planet_eccentricity: Some(ValueRange::new(0.0, maximum_eccentricity)),
            ..GenerationOverrides::default()
        },
        habitability_screen: HabitabilityScreenSettings {
            cells_per_side: 8,
            stellar_phase_samples: 8,
            ..HabitabilityScreenSettings::default()
        },
        ..GenerationConfig::default()
    }
    .resolve()
    .unwrap()
}

#[test]
fn raster_keeps_stability_and_flux_classifications_independent() {
    let system = SystemId(31);
    let stars = vec![star(
        BodyId::star(system),
        SOLAR_MASS_KG,
        SOLAR_RADIUS_M,
        None,
        None,
    )];
    let settings = resolved_settings((0.8, 1.2), 0.0);

    let screens = evaluate_orbital_family_screens(&stars, &[], &settings).unwrap();
    assert_eq!(screens.len(), 1);
    let screen = &screens[0];
    assert_eq!(screen.cells.len(), 64);
    assert!(screen.grid_half_extent_m >= 2.0 * ASTRONOMICAL_UNIT_M);

    let near_star = screen.cells[4 * 8 + 4];
    assert!(!near_star.stable_circular_reference_radius);
    assert!(near_star.mean_flux_earth.unwrap() > settings.habitability_screen.max_mean_flux_earth);
    assert!(!near_star.within_flux_range);

    let stable_cell = screen.cells[5 * 8 + 5];
    assert!(stable_cell.stable_circular_reference_radius);
    assert!(stable_cell.within_flux_range);
    assert!(stable_cell.is_potentially_habitable());

    let flux_only_cell = screen.cells[3 * 8];
    assert!(!flux_only_cell.stable_circular_reference_radius);
    assert!(flux_only_cell.within_flux_range);
    assert!(!flux_only_cell.is_potentially_habitable());

    let distant_corner = screen.cells[0];
    assert!(!distant_corner.within_flux_range);
}

#[test]
fn a_cell_inside_the_star_is_invalid_and_never_green() {
    let system = SystemId(32);
    let stars = vec![star(
        BodyId::star(system),
        SOLAR_MASS_KG,
        0.4 * ASTRONOMICAL_UNIT_M,
        None,
        None,
    )];
    let settings = resolved_settings((0.8, 1.2), 0.0);

    let screens = evaluate_orbital_family_screens(&stars, &[], &settings).unwrap();
    let inside_star = screens[0].cells[4 * 8 + 4];
    assert_eq!(inside_star.mean_flux_earth, None);
    assert!(!inside_star.within_flux_range);
    assert!(!inside_star.is_potentially_habitable());
}

#[test]
fn solar_flux_at_one_au_normalizes_to_one_earth_equivalent() {
    let system = SystemId(35);
    let stars = vec![star(
        BodyId::star(system),
        SOLAR_MASS_KG,
        SOLAR_RADIUS_M,
        None,
        None,
    )];
    let sources = super::flux::stellar_sources(&stars).unwrap();
    let phases = [PhaseSnapshot {
        frames: Vec::new(),
        stars: vec![OrbitalPosition::ZERO],
    }];

    let flux = super::flux::mean_flux_earth(
        FamilyCenter::Star(0),
        OrbitalPosition {
            x_m: ASTRONOMICAL_UNIT_M,
            y_m: 0.0,
            z_m: 0.0,
        },
        &phases,
        &sources,
    )
    .unwrap();
    assert!((flux - 1.0).abs() < 1.0e-12);
}

#[test]
fn triple_flux_sums_each_stellar_source() {
    let system = SystemId(36);
    let stars = vec![
        star(
            BodyId::star(system),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            None,
            None,
        ),
        star(
            BodyId::star_companion(system, 1),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            None,
            None,
        ),
        star(
            BodyId::star_companion(system, 2),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            None,
            None,
        ),
    ];
    let sources = super::flux::stellar_sources(&stars).unwrap();
    let phases = [PhaseSnapshot {
        frames: Vec::new(),
        stars: vec![
            OrbitalPosition::ZERO,
            OrbitalPosition {
                x_m: 0.5 * ASTRONOMICAL_UNIT_M,
                y_m: 0.0,
                z_m: 0.0,
            },
            OrbitalPosition {
                x_m: -ASTRONOMICAL_UNIT_M,
                y_m: 0.0,
                z_m: 0.0,
            },
        ],
    }];

    let flux = super::flux::mean_flux_earth(
        FamilyCenter::Star(0),
        OrbitalPosition {
            x_m: ASTRONOMICAL_UNIT_M,
            y_m: 0.0,
            z_m: 0.0,
        },
        &phases,
        &sources,
    )
    .unwrap();
    assert!((flux - 5.25).abs() < 1.0e-12);
}

#[test]
fn grid_cell_boundaries_are_finite_and_half_open_at_the_outer_edges() {
    let system = SystemId(37);
    let screen = OrbitalFamilyScreen {
        id: OrbitalFamilyId::Circumstellar {
            host: BodyId::star(system),
        },
        plane_reference: None,
        stable_semi_major_axis_range_m: ValueRange::new(1.0, 10.0),
        grid_half_extent_m: 10.0,
        cells: Vec::new(),
    };
    let settings = HabitabilityScreenSettings {
        cells_per_side: 8,
        ..HabitabilityScreenSettings::default()
    };

    assert_eq!(
        super::grid::cell_index(&screen, settings, -10.0, -10.0),
        Some(0)
    );
    assert_eq!(
        super::grid::cell_index(&screen, settings, 0.0, 0.0),
        Some(36)
    );
    assert_eq!(
        super::grid::cell_index(&screen, settings, 9.999, 9.999),
        Some(63)
    );
    assert_eq!(super::grid::cell_index(&screen, settings, 10.0, 0.0), None);
    assert_eq!(
        super::grid::cell_index(&screen, settings, -10.001, 0.0),
        None
    );
    assert_eq!(
        super::grid::cell_index(&screen, settings, f64::NAN, 0.0),
        None
    );
}

#[test]
fn eccentric_orbit_flux_coverage_counts_only_the_sampled_in_range_positions() {
    let side = 8_u16;
    let extent_m = 10.0 * ASTRONOMICAL_UNIT_M;
    let settings = HabitabilityScreenSettings {
        cells_per_side: side,
        stellar_phase_samples: 4,
        ..HabitabilityScreenSettings::default()
    };
    let mut orbit = orbit(5.0 * ASTRONOMICAL_UNIT_M, 0.0);
    orbit.eccentricity = 0.4;
    let family_id = OrbitalFamilyId::Circumstellar {
        host: BodyId::star(SystemId(38)),
    };
    let mut family = OrbitalFamilyScreen {
        id: family_id,
        plane_reference: None,
        stable_semi_major_axis_range_m: ValueRange::new(1.0, extent_m),
        grid_half_extent_m: extent_m,
        cells: vec![
            HabitabilityCell {
                mean_flux_earth: Some(0.5),
                stable_circular_reference_radius: true,
                within_flux_range: false,
                suppressed_by_circumstellar_sweep: false,
            };
            usize::from(side) * usize::from(side)
        ],
    };
    for mean_anomaly_rad in [0.0, std::f64::consts::PI] {
        let position = orbit.position_at_mean_anomaly(mean_anomaly_rad).unwrap();
        let index = super::grid::cell_index(&family, settings, position.x_m, position.y_m).unwrap();
        family.cells[index].within_flux_range = true;
    }

    let coverage = super::planet_assessment::orbit_flux_coverage(orbit, &family, settings).unwrap();
    let repeated = super::planet_assessment::orbit_flux_coverage(orbit, &family, settings).unwrap();
    assert_eq!(coverage, 0.5);
    assert_eq!(coverage, repeated);
}

#[test]
fn stellar_sources_reject_nonpositive_radius_and_nonfinite_luminosity() {
    let system = SystemId(39);
    let mut invalid_radius = star(
        BodyId::star(system),
        SOLAR_MASS_KG,
        SOLAR_RADIUS_M,
        None,
        None,
    );
    invalid_radius.radius_m = 0.0;
    assert!(matches!(
        super::flux::stellar_sources(&[invalid_radius]),
        Err(HabitabilityScreenGenerationError::InvalidStellarProperties(
            _
        ))
    ));

    let mut invalid_luminosity = star(
        BodyId::star(system),
        SOLAR_MASS_KG,
        SOLAR_RADIUS_M,
        None,
        None,
    );
    invalid_luminosity.luminosity_w = Some(f64::INFINITY);
    assert!(matches!(
        super::flux::stellar_sources(&[invalid_luminosity]),
        Err(HabitabilityScreenGenerationError::InvalidStellarProperties(
            _
        ))
    ));
}

#[test]
fn binary_flux_sums_both_stars_and_is_deterministic() {
    let system = SystemId(33);
    let frame_id = OrbitalFrameId { system, index: 0 };
    let separation_m = 0.02 * ASTRONOMICAL_UNIT_M;
    let frames = vec![frame(
        frame_id,
        None,
        2.0 * SOLAR_MASS_KG,
        Some(orbit(separation_m, 0.0)),
        None,
    )];
    let component_orbit = 0.5 * separation_m;
    let stars = vec![
        star(
            BodyId::star(system),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            Some(frame_id),
            Some(orbit(component_orbit, 0.0)),
        ),
        star(
            BodyId::star_companion(system, 1),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            Some(frame_id),
            Some(orbit(component_orbit, std::f64::consts::PI)),
        ),
    ];
    let settings = resolved_settings((0.3, 1.0), 0.0);

    let first = evaluate_orbital_family_screens(&stars, &frames, &settings).unwrap();
    let second = evaluate_orbital_family_screens(&stars, &frames, &settings).unwrap();
    assert_eq!(first, second);
    let p_family = first
        .iter()
        .find(|screen| {
            matches!(
                screen.id,
                OrbitalFamilyId::Circumbarycentric { frame } if frame == frame_id
            )
        })
        .unwrap();
    let flux = p_family.cells[4 * 8 + 6].mean_flux_earth.unwrap();
    assert!(
        (4.0..6.0).contains(&flux),
        "expected both stellar sources, got {flux}"
    );
}

#[test]
fn triple_phase_ensemble_moves_outer_and_inner_orbits_deterministically() {
    let system = SystemId(34);
    let root_id = OrbitalFrameId { system, index: 0 };
    let inner_id = OrbitalFrameId { system, index: 1 };
    let frames = vec![
        frame(
            root_id,
            None,
            3.0 * SOLAR_MASS_KG,
            Some(orbit(3.0 * ASTRONOMICAL_UNIT_M, 0.0)),
            None,
        ),
        frame(
            inner_id,
            Some(root_id),
            2.0 * SOLAR_MASS_KG,
            Some(orbit(0.02 * ASTRONOMICAL_UNIT_M, 0.0)),
            Some(orbit(ASTRONOMICAL_UNIT_M, 0.0)),
        ),
    ];
    let stars = vec![
        star(
            BodyId::star(system),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            Some(inner_id),
            Some(orbit(0.01 * ASTRONOMICAL_UNIT_M, 0.0)),
        ),
        star(
            BodyId::star_companion(system, 1),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            Some(inner_id),
            Some(orbit(0.01 * ASTRONOMICAL_UNIT_M, std::f64::consts::PI)),
        ),
        star(
            BodyId::star_companion(system, 2),
            SOLAR_MASS_KG,
            SOLAR_RADIUS_M,
            Some(root_id),
            Some(orbit(2.0 * ASTRONOMICAL_UNIT_M, std::f64::consts::PI)),
        ),
    ];

    let first = evaluate_phase_ensemble(&stars, &frames, 8).unwrap();
    let repeated = evaluate_phase_ensemble(&stars, &frames, 8).unwrap();
    assert_eq!(first[0].stars[2], repeated[0].stars[2]);
    assert_ne!(first[0].stars[2], first[1].stars[2]);
    assert_ne!(first[0].stars[0], first[1].stars[0]);
}
