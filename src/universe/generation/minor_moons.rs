use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, MINOR_BODY_SHAPE_GENERATOR_VERSION,
    MinorBodyShapeDescriptor, OrbitElements, RING_CROSSING_MINOR_MOON_INDEX,
    RING_EMBEDDED_MINOR_MOON_INDEX, ResolvedGenerationConfig, RingGenerationOutcome, SpinState,
    SystemId,
};
use super::GenerationError;
use super::orbit_layout::{self, MoonOrbitBounds, orbit_elements};
use super::orbit_limits;
use super::physical::{ensure_body_values, ensure_positive_finite, mass_from_radius_and_density};
use super::random::{GenerationStage, rng_for, sample_count, sample_log_range, sample_range};

#[derive(Clone, Copy)]
struct PlanetMinorPlan {
    count: u8,
    bounds: Option<MoonOrbitBounds>,
}

pub(super) fn append_minor_moons(
    seed: u64,
    system_id: SystemId,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
    bodies: &mut Vec<BodyRecord>,
) -> Result<(), GenerationError> {
    let planets: Vec<_> = bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .collect();
    let has_forced_ring_specimen = settings.minor_moons.force_ring_crossing_specimen
        || settings.minor_moons.force_ring_embedded_specimen;
    let ring_fixture_host = if has_forced_ring_specimen {
        Some(
            innermost_ringed_gas_giant(&planets)
                .ok_or(GenerationError::MissingForcedRingSpecimenHost)?,
        )
    } else {
        None
    };

    let mut plans = vec![None; usize::from(super::super::model::MAX_PLANETS)];
    let forced_fixture_count = usize::from(settings.minor_moons.force_ring_crossing_specimen)
        + usize::from(settings.minor_moons.force_ring_embedded_specimen);
    let mut generated_count = usize::from(ring_fixture_host.is_some()) * forced_fixture_count;
    for planet in &planets {
        let BodyPath::Planet { index } = planet.id.path else {
            continue;
        };
        let bounds = stable_minor_orbit_bounds(planet, stellar_mass_kg, settings);
        let mut count_rng = rng_for(seed, planet.id.path, GenerationStage::MinorMoonCount);
        let sampled_count = sample_count(&mut count_rng, settings.minor_moons.count_per_planet);
        let count = if bounds.is_some() { sampled_count } else { 0 };
        generated_count += usize::from(count);
        plans[usize::from(index)] = Some(PlanetMinorPlan { count, bounds });
    }

    let original = std::mem::take(bodies);
    let mut remaining = original.into_iter().peekable();
    let mut ordered = Vec::with_capacity(remaining.len() + generated_count);
    while let Some(body) = remaining.next() {
        let BodyPath::Planet { index } = body.id.path else {
            ordered.push(body);
            continue;
        };
        let plan = plans[usize::from(index)].unwrap_or(PlanetMinorPlan {
            count: 0,
            bounds: None,
        });
        let is_ring_fixture_host = ring_fixture_host == Some(body.id);
        let is_crossing_host =
            is_ring_fixture_host && settings.minor_moons.force_ring_crossing_specimen;
        let is_embedded_host =
            is_ring_fixture_host && settings.minor_moons.force_ring_embedded_specimen;
        let mut minors = Vec::with_capacity(
            usize::from(plan.count) + usize::from(is_crossing_host) + usize::from(is_embedded_host),
        );
        if plan.count > 0 {
            let bounds = plan.bounds.ok_or(GenerationError::InvalidDerivedValue(
                "minor moon stable orbit bounds",
            ))?;
            for minor_index in 0..plan.count {
                minors.push(generate_minor_moon(
                    seed,
                    system_id,
                    index,
                    minor_index.into(),
                    &body,
                    minor_orbit(
                        seed,
                        index,
                        minor_index,
                        plan.count,
                        bounds,
                        &body,
                        settings,
                    )?,
                    settings,
                )?);
            }
        }
        if is_crossing_host {
            minors.push(generate_ring_crossing_specimen(
                seed, system_id, index, &body, settings,
            )?);
        }
        if is_embedded_host {
            minors.push(generate_ring_embedded_specimen(
                seed, system_id, index, &body, settings,
            )?);
        }

        let parent_id = body.id;
        ordered.push(body);
        while remaining.peek().is_some_and(|candidate| {
            candidate.parent == Some(parent_id)
                && matches!(candidate.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
        }) {
            if let Some(major_moon) = remaining.next() {
                ordered.push(major_moon);
            }
        }
        ordered.extend(minors);
    }
    *bodies = ordered;
    Ok(())
}

fn innermost_ringed_gas_giant(planets: &[&BodyRecord]) -> Option<BodyId> {
    planets
        .iter()
        .copied()
        .filter(|planet| {
            planet.kind == BodyKind::GasGiant
                && matches!(
                    planet.ring_generation,
                    Some(RingGenerationOutcome::Generated { .. })
                )
        })
        .min_by(|left, right| {
            left.orbit
                .map(|orbit| orbit.semi_major_axis_m)
                .unwrap_or(f64::INFINITY)
                .total_cmp(
                    &right
                        .orbit
                        .map(|orbit| orbit.semi_major_axis_m)
                        .unwrap_or(f64::INFINITY),
                )
                .then_with(|| left.id.cmp(&right.id))
        })
        .map(|planet| planet.id)
}

fn stable_minor_orbit_bounds(
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> Option<MoonOrbitBounds> {
    let host_orbit = host.orbit?;
    let hill_radius = orbit_limits::hill_radius_m(host_orbit, host.mass_kg, stellar_mass_kg)?;
    let stable_outer = orbit_limits::stable_hill_outer_radius_m(hill_radius)?;
    let roche_radius = orbit_limits::fluid_roche_radius_m(
        host.mass_kg,
        host.radius_m,
        settings.minor_moons.density_kg_m3.min,
    )?;
    let surface_clearance = host.radius_m + 3.0 * settings.minor_moons.radius_m.max;
    let inner_periapsis = roche_radius.max(surface_clearance);
    let maximum_eccentricity = if settings.minor_moons.high_eccentricity_probability > 0.0 {
        settings.minor_moons.high_eccentricity.max
    } else {
        settings.minor_moons.cold_eccentricity.max
    };
    let inner_axis = inner_periapsis / (1.0 - maximum_eccentricity);
    let outer_axis = stable_outer / (1.0 + maximum_eccentricity);
    (inner_axis.is_finite() && outer_axis.is_finite() && outer_axis > inner_axis).then_some(
        MoonOrbitBounds {
            inner_m: inner_axis,
            outer_m: outer_axis,
        },
    )
}

fn minor_orbit(
    seed: u64,
    planet_index: u8,
    minor_index: u8,
    count: u8,
    bounds: MoonOrbitBounds,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<OrbitElements, GenerationError> {
    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: minor_index.into(),
    };
    let mut mode_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitMode);
    let eccentricity_range =
        if mode_rng.random_bool(settings.minor_moons.high_eccentricity_probability) {
            settings.minor_moons.high_eccentricity
        } else {
            settings.minor_moons.cold_eccentricity
        };
    let mut shape_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitShape);
    let eccentricity = sample_range(&mut shape_rng, eccentricity_range);
    let mut axis_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitAxis);
    let semi_major_axis_m = sample_orbit_axis(bounds, count, minor_index, &mut axis_rng);
    let mut plane_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPlane);
    let (inclination_rad, longitude_ascending_node_rad) =
        orbit_layout::sample_minor_moon_orbit_plane(
            host.spin.pole_system,
            &mut plane_rng,
            settings.minor_moons.orbital_plane_tilt_std_dev_rad,
            0.0,
        )
        .ok_or(GenerationError::InvalidDerivedValue(
            "minor moon orbital plane",
        ))?;
    let mut orientation_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitOrientation);
    let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
    let mut phase_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPhase);
    Ok(orbit_elements(
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        argument_of_periapsis_rad,
        phase_rng.random_range(0.0..std::f64::consts::TAU),
        None,
    ))
}

fn sample_orbit_axis(
    bounds: MoonOrbitBounds,
    count: u8,
    index: u8,
    rng: &mut rand_chacha::ChaCha8Rng,
) -> f64 {
    let log_min = bounds.inner_m.ln();
    let log_step = (bounds.outer_m.ln() - log_min) / (f64::from(count) + 1.0);
    let jitter = rng.random_range(-0.1..=0.1);
    (log_min + (f64::from(index) + 1.0 + jitter) * log_step).exp()
}

fn generate_minor_moon(
    seed: u64,
    system_id: SystemId,
    planet_index: u8,
    minor_index: u16,
    host: &BodyRecord,
    orbit: OrbitElements,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index,
    };
    let (mass_kg, radius_m, spin, shape) =
        sample_minor_body_properties(seed, path, host, settings)?;
    Ok(BodyRecord {
        id: BodyId::minor_moon(system_id, planet_index, minor_index),
        parent: Some(host.id),
        parent_frame: None,
        kind: BodyKind::MinorMoon,
        mass_kg,
        radius_m,
        luminosity_w: None,
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin,
        spin_is_override: false,
        orbit: Some(orbit),
        orbit_is_override: false,
        minor_body_shape: Some(shape),
        ring_generation: None,
    })
}

fn generate_ring_crossing_specimen(
    seed: u64,
    system_id: SystemId,
    planet_index: u8,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return Err(GenerationError::ForcedRingCrossingUnavailable { host: host.id });
    };
    // This reserved, deterministic wake specimen intentionally occupies the dense ring zone.
    // Ordinary minor moons respect the fluid Roche estimate; the fixture instead only has to
    // stay outside the host surface and inside the stable Hill boundary.
    let semi_major_axis_m = (profile.inner_radius_m * profile.outer_radius_m).sqrt();
    let maximum_node_eccentricity = (1.0 - profile.inner_radius_m / semi_major_axis_m)
        .min(profile.outer_radius_m / semi_major_axis_m - 1.0);
    let eccentricity = 0.5 * maximum_node_eccentricity;
    let periapsis_m = semi_major_axis_m * (1.0 - eccentricity);
    let apoapsis_m = semi_major_axis_m * (1.0 + eccentricity);
    if !eccentricity.is_finite()
        || eccentricity <= 0.0
        || periapsis_m <= host.radius_m
        || apoapsis_m > profile.stable_outer_bound_m
    {
        return Err(GenerationError::ForcedRingCrossingUnavailable { host: host.id });
    }

    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: RING_CROSSING_MINOR_MOON_INDEX,
    };
    let mut plane_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPlane);
    let (inclination_rad, longitude_ascending_node_rad) =
        orbit_layout::sample_minor_moon_orbit_plane(
            host.spin.pole_system,
            &mut plane_rng,
            settings.minor_moons.orbital_plane_tilt_std_dev_rad,
            settings.minor_moons.ring_crossing_inclination_rad,
        )
        .ok_or(GenerationError::InvalidDerivedValue(
            "ring-crossing orbital plane",
        ))?;
    let mut phase_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPhase);
    let orbit = orbit_elements(
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        0.0,
        phase_rng.random_range(0.0..std::f64::consts::TAU),
        None,
    );
    generate_minor_moon(
        seed,
        system_id,
        planet_index,
        RING_CROSSING_MINOR_MOON_INDEX,
        host,
        orbit,
        settings,
    )
}

fn generate_ring_embedded_specimen(
    seed: u64,
    system_id: SystemId,
    planet_index: u8,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return Err(GenerationError::ForcedRingEmbeddedUnavailable { host: host.id });
    };

    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let semi_major_axis_m = profile.inner_radius_m + 0.05 * ring_width_m;
    let passes_clear_of_crossing_fixture = if settings.minor_moons.force_ring_crossing_specimen {
        let crossing_axis_m = (profile.inner_radius_m * profile.outer_radius_m).sqrt();
        let maximum_node_eccentricity = (1.0 - profile.inner_radius_m / crossing_axis_m)
            .min(profile.outer_radius_m / crossing_axis_m - 1.0);
        let crossing_periapsis_m = crossing_axis_m * (1.0 - 0.5 * maximum_node_eccentricity);
        semi_major_axis_m < crossing_periapsis_m
    } else {
        true
    };
    if !ring_width_m.is_finite()
        || ring_width_m <= 0.0
        || !semi_major_axis_m.is_finite()
        || semi_major_axis_m <= host.radius_m
        || semi_major_axis_m >= profile.stable_outer_bound_m
        || !passes_clear_of_crossing_fixture
    {
        return Err(GenerationError::ForcedRingEmbeddedUnavailable { host: host.id });
    }

    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: RING_EMBEDDED_MINOR_MOON_INDEX,
    };
    let mut plane_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPlane);
    let (inclination_rad, longitude_ascending_node_rad) =
        orbit_layout::sample_minor_moon_orbit_plane(
            host.spin.pole_system,
            &mut plane_rng,
            0.0,
            0.0,
        )
        .ok_or(GenerationError::InvalidDerivedValue(
            "ring-embedded orbital plane",
        ))?;
    let mut phase_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPhase);
    let orbit = orbit_elements(
        semi_major_axis_m,
        0.0,
        inclination_rad,
        longitude_ascending_node_rad,
        0.0,
        phase_rng.random_range(0.0..std::f64::consts::TAU),
        None,
    );
    generate_minor_moon(
        seed,
        system_id,
        planet_index,
        RING_EMBEDDED_MINOR_MOON_INDEX,
        host,
        orbit,
        settings,
    )
}

fn sample_minor_body_properties(
    seed: u64,
    path: BodyPath,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<(f64, f64, SpinState, MinorBodyShapeDescriptor), GenerationError> {
    let mut physical_rng = rng_for(seed, path, GenerationStage::MinorMoonPhysical);
    let radius_m = sample_log_range(&mut physical_rng, settings.minor_moons.radius_m);
    let density_kg_m3 = sample_range(&mut physical_rng, settings.minor_moons.density_kg_m3);
    let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
    ensure_positive_finite("minor moon mass", mass_kg)?;
    ensure_body_values(mass_kg, radius_m)?;

    let mut spin_rng = rng_for(seed, path, GenerationStage::MinorMoonSpin);
    let spin_period_s = sample_log_range(&mut spin_rng, settings.minor_moons.spin_period_s);
    let direction = if spin_rng.random_bool(0.05) {
        -1.0
    } else {
        1.0
    };
    let spin = SpinState {
        pole_system: host.spin.pole_system,
        angular_speed_rad_s: direction * std::f64::consts::TAU / spin_period_s,
        phase_at_epoch_rad: spin_rng.random_range(0.0..std::f64::consts::TAU),
    };
    let mut shape_rng = rng_for(seed, path, GenerationStage::MinorMoonShape);
    let shape = MinorBodyShapeDescriptor {
        generator_version: MINOR_BODY_SHAPE_GENERATOR_VERSION,
        seed: shape_rng.random(),
    };
    Ok((mass_kg, radius_m, spin, shape))
}
