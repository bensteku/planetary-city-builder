use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, MAX_MOONS_PER_PLANET, MOON_SPACING_RATIO,
    ResolvedGenerationConfig, SpinState, SystemId,
};
use super::GenerationError;
use super::orbit_layout::{self, MoonOrbitBounds, moon_orbit_axis, orbit_elements};
use super::physical::{ensure_body_values, ensure_positive_finite, mass_from_radius_and_density};
use super::random::{GenerationStage, rng_for, sample_count, sample_log_range, sample_range};
use super::spin::tidal_lock_spin;

pub(super) struct MoonPlan {
    bounds: Vec<Option<MoonOrbitBounds>>,
    counts: Vec<u8>,
    pub(super) total_count: u8,
}

pub(super) fn plan_moons(
    seed: u64,
    planets: &[BodyRecord],
    star_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> Result<MoonPlan, super::GenerationError> {
    let moon_bounds: Vec<Option<MoonOrbitBounds>> = planets
        .iter()
        .map(|planet| orbit_layout::stable_moon_orbit_bounds(planet, star_mass_kg, settings))
        .collect();
    let moon_capacities: Vec<u8> = moon_bounds
        .iter()
        .map(|bounds| {
            bounds.map_or(0, |bounds| {
                moon_capacity(bounds, settings.moon_eccentricity.max)
            })
        })
        .collect();
    let available_moons: u8 = moon_capacities
        .iter()
        .copied()
        .sum::<u8>()
        .min(settings.moon_count.max);
    if available_moons < settings.moon_count.min {
        return Err(GenerationError::InsufficientStableMoonCapacity {
            requested: settings.moon_count.min,
            available: available_moons,
        });
    }

    let mut moon_count_rng = rng_for(seed, BodyPath::Star, GenerationStage::MoonCount);
    let moon_count = sample_count(
        &mut moon_count_rng,
        CountRange::new(settings.moon_count.min, available_moons),
    );
    let moon_counts = allocate_moons(seed, moon_count, &moon_capacities);
    Ok(MoonPlan {
        bounds: moon_bounds,
        counts: moon_counts,
        total_count: moon_count,
    })
}
fn moon_capacity(bounds: MoonOrbitBounds, max_eccentricity: f64) -> u8 {
    let log_span = bounds.outer_m.ln() - bounds.inner_m.ln();
    let minimum_axis_ratio =
        MOON_SPACING_RATIO * (1.0 + max_eccentricity) / (1.0 - max_eccentricity);
    // Any nonempty stable interval can host one moon; spacing constrains siblings.
    (2..=MAX_MOONS_PER_PLANET)
        .take_while(|count| {
            let log_step = log_span / (f64::from(*count) + 1.0);
            0.8 * log_step >= minimum_axis_ratio.ln()
        })
        .last()
        .unwrap_or(1)
}

fn allocate_moons(seed: u64, count: u8, capacities: &[u8]) -> Vec<u8> {
    let mut allocation = vec![0; capacities.len()];
    let eligible: Vec<usize> = capacities
        .iter()
        .enumerate()
        .filter_map(|(index, capacity)| (*capacity > 0).then_some(index))
        .collect();
    if eligible.is_empty() || count == 0 {
        return allocation;
    }

    let mut rng = rng_for(seed, BodyPath::Star, GenerationStage::MoonHostOrder);
    let start = usize::from(rng.random_range(0..eligible.len() as u8));
    let mut remaining = count;
    for _ in 0..MAX_MOONS_PER_PLANET {
        for offset in 0..eligible.len() {
            let planet_index = eligible[(start + offset) % eligible.len()];
            if allocation[planet_index] < capacities[planet_index] {
                allocation[planet_index] += 1;
                remaining -= 1;
                if remaining == 0 {
                    return allocation;
                }
            }
        }
    }
    allocation
}

pub(super) fn append_planets_and_moons(
    seed: u64,
    id: SystemId,
    planets: Vec<BodyRecord>,
    plan: MoonPlan,
    settings: &ResolvedGenerationConfig,
    bodies: &mut Vec<BodyRecord>,
) -> Result<(), super::GenerationError> {
    for (planet_index, planet) in planets.into_iter().enumerate() {
        let bounds = plan.bounds[planet_index];
        let planet_id = planet.id;
        let planet_mass_kg = planet.mass_kg;
        let planet_spin = planet.spin;
        bodies.push(planet);
        let count = plan.counts[planet_index];
        if count == 0 {
            continue;
        }
        let bounds = bounds.expect("a planet allocated moons has a stable orbit annulus");
        for moon_index in 0..count {
            let path = BodyPath::Moon {
                planet_index: planet_index as u8,
                moon_index,
            };
            let mut kind_rng = rng_for(seed, path, GenerationStage::MoonKind);
            let kind = if kind_rng.random_bool(settings.icy_moon_probability) {
                BodyKind::IcyMoon
            } else {
                BodyKind::RockyMoon
            };

            let mut physical_rng = rng_for(seed, path, GenerationStage::MoonPhysical);
            let radius_m = sample_log_range(&mut physical_rng, settings.moon_radius_m);
            let density_kg_m3 = sample_range(&mut physical_rng, settings.moon_density_kg_m3);
            let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
            ensure_positive_finite("moon mass", mass_kg)?;
            ensure_body_values(mass_kg, radius_m)?;
            let mut shape_rng = rng_for(seed, path, GenerationStage::MoonOrbitShape);
            let eccentricity = sample_range(&mut shape_rng, settings.moon_eccentricity);
            let mut orientation_rng = rng_for(seed, path, GenerationStage::MoonOrbitOrientation);
            let argument_of_periapsis_rad =
                orientation_rng.random_range(0.0..std::f64::consts::TAU);
            let mut axis_rng = rng_for(seed, path, GenerationStage::MoonOrbitAxis);
            let moon_axis_m = moon_orbit_axis(bounds, count, moon_index, &mut axis_rng);
            let mut plane_rng = rng_for(seed, path, GenerationStage::MoonOrbitPlane);
            let (inclination_rad, longitude_ascending_node_rad) =
                orbit_layout::sample_moon_orbit_plane(planet_spin.pole_system, &mut plane_rng)
                    .ok_or(GenerationError::InvalidDerivedValue("moon orbital plane"))?;
            let mut orbit_rng = rng_for(seed, path, GenerationStage::MoonOrbitPhase);
            let orbit = orbit_elements(
                moon_axis_m,
                eccentricity,
                inclination_rad,
                longitude_ascending_node_rad,
                argument_of_periapsis_rad,
                orbit_rng.random_range(0.0..std::f64::consts::TAU),
                None,
            );
            let mut lock_rng = rng_for(seed, path, GenerationStage::MoonTidalLock);
            let spin = if lock_rng.random_bool(settings.moon_tidal_lock_probability) {
                tidal_lock_spin(orbit, planet_mass_kg, mass_kg)?
            } else {
                let mut period_rng = rng_for(seed, path, GenerationStage::MoonSpinPeriod);
                let spin_period_s = sample_log_range(&mut period_rng, settings.moon_spin_period_s);
                let mut direction_rng = rng_for(seed, path, GenerationStage::MoonSpinDirection);
                let direction = if direction_rng.random_bool(0.05) {
                    -1.0
                } else {
                    1.0
                };
                let mut phase_rng = rng_for(seed, path, GenerationStage::MoonSpinPhase);
                SpinState {
                    pole_system: planet_spin.pole_system,
                    angular_speed_rad_s: direction * std::f64::consts::TAU / spin_period_s,
                    phase_at_epoch_rad: phase_rng.random_range(0.0..std::f64::consts::TAU),
                }
            };

            bodies.push(BodyRecord {
                id: BodyId::moon(id, planet_index as u8, moon_index),
                parent: Some(planet_id),
                parent_frame: None,
                kind,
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
                minor_body_shape: None,
                minor_moon_properties: None,
                ring_generation: None,
            });
        }
    }
    Ok(())
}
