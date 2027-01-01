use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, MAX_MOONS_PER_PLANET, MOON_SPACING_RATIO,
    MajorMoonPopulationOutcome, ResolvedGenerationConfig, SpinState, SystemId, ValueRange,
};
use super::GenerationError;
use super::orbit_layout::{self, MoonOrbitBounds, moon_orbit_axis, orbit_elements};
use super::orbital_host::stellar_orbital_host_mass_kg;
use super::physical::{
    ensure_body_values, ensure_positive_finite, mass_from_radius_and_density,
    radius_from_mass_and_density,
};
use super::random::{GenerationStage, rng_for, sample_log_range, sample_range};
use super::spin::tidal_lock_spin;

const MIN_MAJOR_MOON_RADIUS_M: f64 = 0.08 * super::super::model::EARTH_RADIUS_M;
const MAX_MAJOR_MOON_RADIUS_M: f64 = 0.5 * super::super::model::EARTH_RADIUS_M;
const MUTUAL_HILL_CLEARANCE: f64 = 3.0;
const MASS_SPECTRUM_POWER: f64 = 0.2;

pub(super) struct MoonPlan {
    hosts: Vec<HostMoonPlan>,
    pub(super) total_count: u8,
}

struct HostMoonPlan {
    moons: Vec<PlannedMajorMoon>,
    population: MajorMoonPopulationOutcome,
}

struct PlannedMajorMoon {
    kind: BodyKind,
    mass_kg: f64,
    radius_m: f64,
    semi_major_axis_m: f64,
}

pub(super) fn plan_moons(
    seed: u64,
    planets: &[BodyRecord],
    stars: &[BodyRecord],
    frames: &[super::super::model::OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<MoonPlan, GenerationError> {
    let mut hosts = Vec::with_capacity(planets.len());
    let mut total_count = 0_u8;
    for (planet_index, planet) in planets.iter().enumerate() {
        let host_settings = host_settings(planet.kind, settings)?;
        let stellar_host_mass_kg = stellar_orbital_host_mass_kg(planet, stars, frames)?;
        let bounds = orbit_layout::stable_moon_orbit_bounds(planet, stellar_host_mass_kg, settings);
        let capacity = bounds.map_or(0, |bounds| {
            moon_capacity(bounds, settings.moon_eccentricity.max)
        });
        let mut budget_rng = rng_for(
            seed,
            BodyPath::Planet {
                index: planet_index as u8,
            },
            GenerationStage::MoonBudget,
        );
        let occurrence_passed = budget_rng.random_bool(host_settings.occurrence_probability);
        let budget_fraction = if occurrence_passed {
            sample_log_range(&mut budget_rng, host_settings.budget_fraction)
        } else {
            0.0
        };
        let budget_kg = planet.mass_kg * budget_fraction;
        if !budget_kg.is_finite() || budget_kg < 0.0 {
            return Err(GenerationError::InvalidDerivedValue(
                "major-moon mass budget",
            ));
        }

        let mut moons = Vec::with_capacity(usize::from(capacity));
        let mut remaining_budget_kg = budget_kg;
        if occurrence_passed && let Some(bounds) = bounds {
            for moon_index in 0..capacity {
                let Some(moon) = sample_moon_candidate(
                    seed,
                    planet_index as u8,
                    moon_index,
                    remaining_budget_kg,
                    host_settings.moon_mass_kg,
                    settings,
                )?
                else {
                    break;
                };
                remaining_budget_kg -= moon.mass_kg;
                moons.push(moon);
            }
            fit_orbits(
                seed,
                planet_index as u8,
                planet.mass_kg,
                bounds,
                settings,
                &mut moons,
            );
        }

        let generated_mass_kg = moons.iter().map(|moon| moon.mass_kg).sum::<f64>();
        let generated_count = moons.len() as u8;
        let unused_mass_kg = (budget_kg - generated_mass_kg).max(0.0);
        total_count += generated_count;
        hosts.push(HostMoonPlan {
            moons,
            population: MajorMoonPopulationOutcome {
                occurrence_probability: host_settings.occurrence_probability,
                occurrence_passed,
                mass_budget_fraction: budget_fraction,
                budget_kg,
                generated_mass_kg,
                unused_mass_kg,
                generated_count,
                stable_orbit_capacity: capacity,
                stable_annulus_inner_m: bounds.map(|value| value.inner_m),
                stable_annulus_outer_m: bounds.map(|value| value.outer_m),
            },
        });
    }
    Ok(MoonPlan { hosts, total_count })
}

fn host_settings(
    kind: BodyKind,
    settings: &ResolvedGenerationConfig,
) -> Result<HostMoonSettings, GenerationError> {
    let major = settings.major_moons;
    match kind {
        BodyKind::RockyPlanet => Ok(HostMoonSettings {
            occurrence_probability: major.rocky_host_occurrence_probability,
            budget_fraction: major.rocky_mass_budget_fraction,
            moon_mass_kg: major.rocky_moon_mass_kg,
        }),
        BodyKind::GasGiant => Ok(HostMoonSettings {
            occurrence_probability: major.gas_giant_host_occurrence_probability,
            budget_fraction: major.gas_giant_mass_budget_fraction,
            moon_mass_kg: major.gas_giant_moon_mass_kg,
        }),
        _ => Err(GenerationError::InvalidDerivedValue("major-moon host kind")),
    }
}

#[derive(Clone, Copy)]
struct HostMoonSettings {
    occurrence_probability: f64,
    budget_fraction: ValueRange,
    moon_mass_kg: ValueRange,
}

fn sample_moon_candidate(
    seed: u64,
    planet_index: u8,
    moon_index: u8,
    remaining_budget_kg: f64,
    mass_range: ValueRange,
    settings: &ResolvedGenerationConfig,
) -> Result<Option<PlannedMajorMoon>, GenerationError> {
    let path = BodyPath::Moon {
        planet_index,
        moon_index,
    };
    let mut kind_rng = rng_for(seed, path, GenerationStage::MoonKind);
    let icy = kind_rng.random_bool(settings.major_moons.icy_moon_probability);
    let kind = if icy {
        BodyKind::IcyMoon
    } else {
        BodyKind::RockyMoon
    };
    let density_range = if icy {
        settings.major_moons.icy_density_kg_m3
    } else {
        settings.major_moons.rocky_density_kg_m3
    };
    let mut physical_rng = rng_for(seed, path, GenerationStage::MoonPhysical);
    let density_kg_m3 = sample_range(&mut physical_rng, density_range);
    let minimum_size_mass_kg = mass_from_radius_and_density(MIN_MAJOR_MOON_RADIUS_M, density_kg_m3);
    let maximum_size_mass_kg = mass_from_radius_and_density(MAX_MAJOR_MOON_RADIUS_M, density_kg_m3);
    let candidate_min_kg = mass_range.min.max(minimum_size_mass_kg);
    let candidate_max_kg = mass_range
        .max
        .min(maximum_size_mass_kg)
        .min(remaining_budget_kg);
    if candidate_max_kg < candidate_min_kg {
        return Ok(None);
    }

    let mut mass_rng = rng_for(seed, path, GenerationStage::MoonMass);
    let mass_kg = sample_mass_spectrum(
        &mut mass_rng,
        ValueRange::new(candidate_min_kg, candidate_max_kg),
    );
    let radius_m = radius_from_mass_and_density(mass_kg, density_kg_m3);
    ensure_positive_finite("major-moon mass", mass_kg)?;
    ensure_body_values(mass_kg, radius_m)?;
    Ok(Some(PlannedMajorMoon {
        kind,
        mass_kg,
        radius_m,
        semi_major_axis_m: 0.0,
    }))
}

fn sample_mass_spectrum(rng: &mut rand_chacha::ChaCha8Rng, range: ValueRange) -> f64 {
    if range.min == range.max {
        return range.min;
    }
    let fraction = rng.random::<f64>().powf(MASS_SPECTRUM_POWER);
    (range.min.ln() + fraction * (range.max.ln() - range.min.ln())).exp()
}

fn fit_orbits(
    seed: u64,
    planet_index: u8,
    host_mass_kg: f64,
    bounds: MoonOrbitBounds,
    settings: &ResolvedGenerationConfig,
    moons: &mut Vec<PlannedMajorMoon>,
) {
    let initial_count = moons.len();
    for count in (1..=initial_count).rev() {
        let axes: Vec<_> = (0..count)
            .map(|index| {
                let path = BodyPath::Moon {
                    planet_index,
                    moon_index: index as u8,
                };
                let mut axis_rng = rng_for(seed, path, GenerationStage::MoonOrbitAxis);
                moon_orbit_axis(bounds, count as u8, index as u8, &mut axis_rng)
            })
            .collect();
        if orbit_slots_are_stable(host_mass_kg, &moons[..count], &axes, settings) {
            moons.truncate(count);
            for (moon, axis) in moons.iter_mut().zip(axes) {
                moon.semi_major_axis_m = axis;
            }
            return;
        }
    }
    moons.clear();
}

fn orbit_slots_are_stable(
    host_mass_kg: f64,
    moons: &[PlannedMajorMoon],
    axes: &[f64],
    settings: &ResolvedGenerationConfig,
) -> bool {
    let eccentricity = settings.moon_eccentricity.max;
    let radial_ratio = MOON_SPACING_RATIO * (1.0 + eccentricity) / (1.0 - eccentricity);
    moons
        .windows(2)
        .zip(axes.windows(2))
        .all(|(pair, axis_pair)| {
            let [inner_axis, outer_axis] = [axis_pair[0], axis_pair[1]];
            let radial_clearance = outer_axis / inner_axis >= radial_ratio;
            let mutual_hill_radius = ((pair[0].mass_kg + pair[1].mass_kg) / (3.0 * host_mass_kg))
                .cbrt()
                * (inner_axis + outer_axis)
                * 0.5;
            radial_clearance
                && outer_axis - inner_axis >= MUTUAL_HILL_CLEARANCE * mutual_hill_radius
        })
}

fn moon_capacity(bounds: MoonOrbitBounds, max_eccentricity: f64) -> u8 {
    let log_span = bounds.outer_m.ln() - bounds.inner_m.ln();
    let minimum_axis_ratio =
        MOON_SPACING_RATIO * (1.0 + max_eccentricity) / (1.0 - max_eccentricity);
    (2..=MAX_MOONS_PER_PLANET)
        .take_while(|count| {
            let log_step = log_span / (f64::from(*count) + 1.0);
            0.9 * log_step >= minimum_axis_ratio.ln()
        })
        .last()
        .unwrap_or(1)
}

pub(super) fn append_planets_and_moons(
    seed: u64,
    id: SystemId,
    planets: Vec<BodyRecord>,
    plan: MoonPlan,
    settings: &ResolvedGenerationConfig,
    bodies: &mut Vec<BodyRecord>,
) -> Result<(), GenerationError> {
    for (planet_index, (mut planet, host_plan)) in planets.into_iter().zip(plan.hosts).enumerate() {
        let planet_id = planet.id;
        let planet_mass_kg = planet.mass_kg;
        let planet_spin = planet.spin;
        planet.major_moon_population = Some(host_plan.population);
        bodies.push(planet);
        for (moon_index, planned) in host_plan.moons.into_iter().enumerate() {
            let path = BodyPath::Moon {
                planet_index: planet_index as u8,
                moon_index: moon_index as u8,
            };
            let mut shape_rng = rng_for(seed, path, GenerationStage::MoonOrbitShape);
            let eccentricity = sample_range(&mut shape_rng, settings.moon_eccentricity);
            let mut orientation_rng = rng_for(seed, path, GenerationStage::MoonOrbitOrientation);
            let argument_of_periapsis_rad =
                orientation_rng.random_range(0.0..std::f64::consts::TAU);
            let mut plane_rng = rng_for(seed, path, GenerationStage::MoonOrbitPlane);
            let (inclination_rad, longitude_ascending_node_rad) =
                orbit_layout::sample_moon_orbit_plane(planet_spin.pole_system, &mut plane_rng)
                    .ok_or(GenerationError::InvalidDerivedValue("moon orbital plane"))?;
            let mut orbit_rng = rng_for(seed, path, GenerationStage::MoonOrbitPhase);
            let orbit = orbit_elements(
                planned.semi_major_axis_m,
                eccentricity,
                inclination_rad,
                longitude_ascending_node_rad,
                argument_of_periapsis_rad,
                orbit_rng.random_range(0.0..std::f64::consts::TAU),
                None,
            );
            let mut lock_rng = rng_for(seed, path, GenerationStage::MoonTidalLock);
            let spin = if lock_rng.random_bool(settings.moon_tidal_lock_probability) {
                tidal_lock_spin(orbit, planet_mass_kg, planned.mass_kg)?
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
            let body_id = BodyId::moon(id, planet_index as u8, moon_index as u8);
            bodies.push(BodyRecord {
                id: body_id,
                name: body_id.to_string(),
                parent: Some(planet_id),
                parent_frame: None,
                kind: planned.kind,
                mass_kg: planned.mass_kg,
                radius_m: planned.radius_m,
                luminosity_w: None,
                luminosity_is_override: false,
                radius_is_override: false,
                mass_is_override: false,
                spin,
                spin_is_override: false,
                accretion_disk: None,
                orbit: Some(orbit),
                orbit_is_override: false,
                minor_body_shape: None,
                minor_moon_properties: None,
                ring_generation: None,
                major_moon_population: None,
            });
        }
    }
    Ok(())
}
