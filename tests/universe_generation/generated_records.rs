use super::*;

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
