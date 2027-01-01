use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, MinorMoonOrbitClass, ResolvedGenerationConfig, SystemId,
};
use super::GenerationError;
use super::minor_moon_orbits;
use super::minor_moon_population;
use super::minor_moon_properties;
use super::orbital_host::{stellar_orbital_host_luminosity_w, stellar_orbital_host_mass_kg};
use super::random::{GenerationStage, rng_for};

pub(super) fn append_minor_moons(
    seed: u64,
    system_id: SystemId,
    stars: &[BodyRecord],
    frames: &[super::super::model::OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
    bodies: &mut Vec<BodyRecord>,
) -> Result<(), GenerationError> {
    let original = std::mem::take(bodies);
    let mut remaining = original.into_iter().peekable();
    let mut ordered = Vec::with_capacity(remaining.len() + 16);
    while let Some(host) = remaining.next() {
        if !matches!(host.kind, BodyKind::RockyPlanet | BodyKind::GasGiant) {
            ordered.push(host);
            continue;
        }

        let host_id = host.id;
        let host_for_generation = host.clone();
        let stellar_host_mass_kg = stellar_orbital_host_mass_kg(&host, stars, frames)?;
        let stellar_host_luminosity_w = stellar_orbital_host_luminosity_w(&host, stars, frames)?;
        let stable_bounds =
            minor_moon_orbits::ring_plane_bounds(&host, stellar_host_mass_kg, settings);
        let ring_band =
            minor_moon_orbits::embedded_ring_band(&host, stellar_host_mass_kg, settings);
        let sampled_count = if stable_bounds.is_some() {
            minor_moon_population::sample_population_count(seed, &host, settings)
        } else {
            0
        };
        let count = if ring_band.is_some()
            && settings.minor_moons.count_per_planet.max
                >= minor_moon_population::MIN_RING_PLANE_MOONLETS
        {
            sampled_count.max(minor_moon_population::MIN_RING_PLANE_MOONLETS)
        } else {
            sampled_count
        };
        ordered.push(host);
        while remaining.peek().is_some_and(|candidate| {
            candidate.parent == Some(host_id)
                && matches!(candidate.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
        }) {
            if let Some(major_moon) = remaining.next() {
                ordered.push(major_moon);
            }
        }
        if count == 0 {
            continue;
        }

        let host = &host_for_generation;
        let ring_plane_slots = ring_band
            .zip(stable_bounds)
            .map(|(ring_band, bounds)| {
                minor_moon_population::ring_plane_slots(
                    seed, host, count, ring_band, bounds, settings,
                )
            })
            .unwrap_or_default();
        for minor_index in 0..count {
            let ring_orbit = ring_plane_slots
                .iter()
                .find_map(|(slot, orbit)| (*slot == minor_index).then_some(*orbit));
            let class = if ring_orbit.is_some() {
                MinorMoonOrbitClass::RingPlane
            } else {
                sample_orbit_class(
                    seed,
                    host.id.path,
                    minor_index,
                    host,
                    stellar_host_mass_kg,
                    settings,
                )
            };
            let planet_index = match host.id.path {
                BodyPath::Planet { index } => index,
                _ => return Err(GenerationError::InvalidDerivedValue("minor moon host path")),
            };
            let orbit = minor_moon_orbits::minor_orbit(minor_moon_orbits::MinorMoonOrbitRequest {
                seed,
                planet_index,
                minor_index,
                count,
                host,
                stellar_mass_kg: stellar_host_mass_kg,
                class,
                ring_orbit,
                settings,
            })?;
            let body = generate_minor_moon(MinorMoonGenerationRequest {
                seed,
                system_id,
                minor_index,
                host,
                orbit,
                total_stellar_luminosity_w: stellar_host_luminosity_w,
                class,
                settings,
            })?;
            ordered.push(body);
        }
    }
    *bodies = ordered;
    Ok(())
}

fn sample_orbit_class(
    seed: u64,
    host_path: BodyPath,
    minor_index: u8,
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> MinorMoonOrbitClass {
    let path = match host_path {
        BodyPath::Planet { index } => BodyPath::MinorMoon {
            planet_index: index,
            minor_index: u16::from(minor_index),
        },
        _ => return MinorMoonOrbitClass::Regular,
    };
    let mut mode_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitMode);
    if mode_rng.random_bool(settings.minor_moons.high_eccentricity_probability)
        && minor_moon_orbits::irregular_orbits_available(host, stellar_mass_kg, settings)
    {
        MinorMoonOrbitClass::Irregular
    } else {
        MinorMoonOrbitClass::Regular
    }
}

struct MinorMoonGenerationRequest<'a> {
    seed: u64,
    system_id: SystemId,
    minor_index: u8,
    host: &'a BodyRecord,
    orbit: super::super::model::OrbitElements,
    total_stellar_luminosity_w: f64,
    class: MinorMoonOrbitClass,
    settings: &'a ResolvedGenerationConfig,
}

fn generate_minor_moon(
    request: MinorMoonGenerationRequest<'_>,
) -> Result<BodyRecord, GenerationError> {
    let MinorMoonGenerationRequest {
        seed,
        system_id,
        minor_index,
        host,
        orbit,
        total_stellar_luminosity_w,
        class,
        settings,
    } = request;
    let BodyPath::Planet {
        index: planet_index,
    } = host.id.path
    else {
        return Err(GenerationError::InvalidDerivedValue("minor moon host path"));
    };
    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: u16::from(minor_index),
    };
    let generated = minor_moon_properties::generate_properties(
        seed,
        path,
        host,
        orbit,
        total_stellar_luminosity_w,
        class,
        settings,
    )?;
    let id = BodyId::minor_moon(system_id, planet_index, u16::from(minor_index));
    Ok(BodyRecord {
        id,
        name: id.to_string(),
        parent: Some(host.id),
        parent_frame: None,
        kind: BodyKind::MinorMoon,
        mass_kg: generated.mass_kg,
        radius_m: generated.radius_m,
        luminosity_w: None,
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin: generated.spin,
        spin_is_override: false,
        accretion_disk: None,
        orbit: Some(orbit),
        orbit_is_override: false,
        minor_body_shape: Some(generated.shape),
        minor_moon_properties: Some(generated.attributes),
        ring_generation: None,
        major_moon_population: None,
    })
}
