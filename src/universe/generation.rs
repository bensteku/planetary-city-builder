use std::fmt;

use bevy::math::{DQuat, DVec3};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, GENERATION_VERSION, GRAVITATIONAL_CONSTANT,
    GeneratedSystem, GenerationConfig, GenerationConfigError, MAX_AUTHORED_ORBITAL_RATE_RAD_S,
    MAX_BODY_MASS_KG, MAX_BODY_RADIUS_M, MAX_MOONS_PER_PLANET, MIN_AUTHORED_ORBITAL_RATE_RAD_S,
    MIN_BODY_RADIUS_M, MOON_SPACING_RATIO, OrbitElements, OrbitalFrameId, OrbitalFrameRecord,
    ResolvedGenerationConfig, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M, SpinState,
    SystemId, ValueRange,
};

const PLANET_ORBIT_JITTER_FRACTION: f64 = 0.1;
const MOON_ROCHE_FACTOR: f64 = 2.5;
const MOON_CLEARANCE_FACTOR: f64 = 3.0;
const MOON_STABLE_HILL_FRACTION: f64 = 0.3;
const SPIN_TILT_SIGMA_RAD: f64 = 16.0_f64.to_radians();
const SPIN_TILT_ISOTROPIC_OUTLIER_PROBABILITY: f64 = 0.05;

#[derive(Clone, Copy)]
#[repr(u8)]
enum GenerationStage {
    PlanetCount = 1,
    MoonCount = 2,
    MoonHostOrder = 3,
    StarPhysical = 4,
    PlanetKind = 5,
    PlanetPhysical = 6,
    PlanetOrbitAxis = 7,
    PlanetOrbitPhase = 8,
    MoonKind = 9,
    MoonPhysical = 10,
    MoonOrbitAxis = 11,
    MoonOrbitPhase = 12,
    PlanetOrbitShape = 13,
    PlanetOrbitOrientation = 14,
    MoonOrbitShape = 15,
    MoonOrbitOrientation = 16,
    PlanetOrbitPlane = 17,
    StarCount = 18,
    StarSpinPeriod = 22,
    StarSpinPole = 23,
    StarSpinPhase = 24,
    PlanetSpinPeriod = 25,
    PlanetSpinPole = 26,
    PlanetSpinPhase = 27,
    FrameOrbitShape = 29,
    FrameOrbitOrientation = 30,
    FrameOrbitPhase = 31,
    StarRadiusMultiplier = 32,
    StarLuminosityMultiplier = 33,
    MoonTidalLock = 34,
    MoonSpinPeriod = 35,
    MoonSpinDirection = 36,
    MoonSpinPhase = 37,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GenerationError {
    InvalidConfig(GenerationConfigError),
    InsufficientStableMoonCapacity { requested: u8, available: u8 },
    InvalidDerivedValue(&'static str),
}

impl fmt::Display for GenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(error) => error.fmt(formatter),
            Self::InsufficientStableMoonCapacity {
                requested,
                available,
            } => write!(
                formatter,
                "requested at least {requested} moons but only {available} stable moon orbits fit"
            ),
            Self::InvalidDerivedValue(name) => {
                write!(formatter, "generated {name} is not finite and positive")
            }
        }
    }
}

impl std::error::Error for GenerationError {}

impl From<GenerationConfigError> for GenerationError {
    fn from(error: GenerationConfigError) -> Self {
        Self::InvalidConfig(error)
    }
}

#[derive(Clone, Copy)]
struct MoonOrbitBounds {
    inner_m: f64,
    outer_m: f64,
}

/// Generate a canonical analytic star system without creating a window or GPU device.
pub fn generate_system(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
) -> Result<GeneratedSystem, GenerationError> {
    let settings = config.resolve()?;
    let mut star_count_rng = rng_for(seed, BodyPath::Star, GenerationStage::StarCount);
    let star_count = sample_profiled_count(
        &mut star_count_rng,
        settings.star_count,
        settings.star_count_probabilities,
    );
    let (frames, mut stars, planet_parent_frame) = generate_stars(seed, id, star_count, &settings)?;
    let star_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
    ensure_positive_finite("total stellar mass", star_mass_kg)?;
    let star_id = stars[0].id;

    let mut count_rng = rng_for(seed, BodyPath::Star, GenerationStage::PlanetCount);
    let planet_count = sample_count(&mut count_rng, settings.planet_count);
    let planet_orbits = generate_planet_orbits(seed, planet_count, settings.planet_orbit_radius_m);
    let star_parent_id = (star_count == 1).then_some(star_id);

    let mut planets = Vec::with_capacity(usize::from(planet_count));
    for (index, orbit_radius_m) in planet_orbits.into_iter().enumerate() {
        let index = index as u8;
        let path = BodyPath::Planet { index };
        let mut kind_rng = rng_for(seed, path, GenerationStage::PlanetKind);
        let kind = if kind_rng.random_bool(settings.gas_giant_probability) {
            BodyKind::GasGiant
        } else {
            BodyKind::RockyPlanet
        };

        let (radius_range, density_range) = match kind {
            BodyKind::RockyPlanet => (
                settings.rocky_planet_radius_m,
                settings.rocky_planet_density_kg_m3,
            ),
            BodyKind::GasGiant => (
                settings.gas_giant_radius_m,
                settings.gas_giant_density_kg_m3,
            ),
            BodyKind::Star | BodyKind::RockyMoon | BodyKind::IcyMoon => {
                return Err(GenerationError::InvalidDerivedValue("planet kind"));
            }
        };
        let mut physical_rng = rng_for(seed, path, GenerationStage::PlanetPhysical);
        let radius_m = sample_log_range(&mut physical_rng, radius_range);
        let density_kg_m3 = sample_range(&mut physical_rng, density_range);
        let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
        ensure_positive_finite("planet mass", mass_kg)?;
        ensure_body_values(mass_kg, radius_m)?;

        let mut shape_rng = rng_for(seed, path, GenerationStage::PlanetOrbitShape);
        let eccentricity = sample_range(&mut shape_rng, settings.planet_eccentricity);
        let mut orientation_rng = rng_for(seed, path, GenerationStage::PlanetOrbitOrientation);
        let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
        let mut plane_rng = rng_for(seed, path, GenerationStage::PlanetOrbitPlane);
        let inclination_rad = sample_range(&mut plane_rng, settings.planet_inclination_rad);
        let longitude_ascending_node_rad = plane_rng.random_range(0.0..std::f64::consts::TAU);
        let mut orbit_rng = rng_for(seed, path, GenerationStage::PlanetOrbitPhase);
        let spin_period_range = if kind == BodyKind::GasGiant {
            settings.gas_giant_spin_period_s
        } else {
            settings.rocky_planet_spin_period_s
        };
        let spin = generate_spin(
            seed,
            path,
            SpinStages {
                period: GenerationStage::PlanetSpinPeriod,
                pole: GenerationStage::PlanetSpinPole,
                phase: GenerationStage::PlanetSpinPhase,
            },
            spin_period_range,
            settings.body_spin_tilt_rad,
            0.05,
        );
        planets.push(BodyRecord {
            id: BodyId::planet(id, index),
            parent: star_parent_id,
            parent_frame: planet_parent_frame,
            kind,
            mass_kg,
            radius_m,
            luminosity_w: None,
            luminosity_is_override: false,
            radius_is_override: false,
            mass_is_override: false,
            spin,
            spin_is_override: false,
            orbit: Some(orbit_elements(
                orbit_radius_m,
                eccentricity,
                inclination_rad,
                longitude_ascending_node_rad,
                argument_of_periapsis_rad,
                orbit_rng.random_range(0.0..std::f64::consts::TAU),
                None,
            )),
            orbit_is_override: false,
        });
    }

    let moon_bounds: Vec<Option<MoonOrbitBounds>> = planets
        .iter()
        .map(|planet| stable_moon_orbit_bounds(planet, star_mass_kg, &settings))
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

    let mut bodies = Vec::with_capacity(stars.len() + planets.len() + usize::from(moon_count));
    bodies.append(&mut stars);
    for (planet_index, planet) in planets.into_iter().enumerate() {
        let bounds = moon_bounds[planet_index];
        let planet_id = planet.id;
        let planet_mass_kg = planet.mass_kg;
        let planet_orbit = planet.orbit.expect("generated planet has orbital elements");
        let planet_spin = planet.spin;
        bodies.push(planet);
        let count = moon_counts[planet_index];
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
            let mut orbit_rng = rng_for(seed, path, GenerationStage::MoonOrbitPhase);
            let orbit = orbit_elements(
                moon_axis_m,
                eccentricity,
                planet_orbit.inclination_rad,
                planet_orbit.longitude_ascending_node_rad,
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
            });
        }
    }

    validate_generated_bodies(&bodies, &frames)?;

    Ok(GeneratedSystem {
        id,
        seed,
        generator_version: GENERATION_VERSION,
        config: GenerationConfig {
            profile_weights: settings.profile_weights,
            overrides: config.overrides,
            gas_giant_appearance: settings.gas_giant_appearance,
        },
        resolved_config: settings,
        frames,
        bodies,
    })
}

fn tidal_lock_spin(
    orbit: OrbitElements,
    parent_mass_kg: f64,
    moon_mass_kg: f64,
) -> Result<SpinState, GenerationError> {
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let pole = DVec3::new(
        sin_node * sin_inclination,
        -cos_node * sin_inclination,
        cos_inclination,
    );
    let alignment = DQuat::from_rotation_arc(DVec3::Z, pole);
    let position = orbit
        .position_at_mean_anomaly(orbit.mean_anomaly_at_epoch_rad)
        .map_err(|_| GenerationError::InvalidDerivedValue("moon tidal-lock orientation"))?;
    let to_parent = -DVec3::new(position.x_m, position.y_m, position.z_m).normalize();
    let aligned_x = alignment * DVec3::X;
    let aligned_y = alignment * DVec3::Y;
    let phase_at_epoch_rad = to_parent.dot(aligned_y).atan2(to_parent.dot(aligned_x));
    let mean_motion_rad_s = orbit.mean_motion_rad_s(parent_mass_kg, moon_mass_kg);
    ensure_positive_finite("moon synchronous spin rate", mean_motion_rad_s)?;

    Ok(SpinState {
        pole_system: pole.to_array(),
        angular_speed_rad_s: mean_motion_rad_s,
        phase_at_epoch_rad,
    })
}

#[derive(Clone, Copy)]
struct SpinStages {
    period: GenerationStage,
    pole: GenerationStage,
    phase: GenerationStage,
}

fn generate_spin(
    seed: u64,
    path: BodyPath,
    stages: SpinStages,
    period_range_s: ValueRange,
    tilt_range_rad: ValueRange,
    retrograde_probability: f64,
) -> SpinState {
    let mut period_rng = rng_for(seed, path, stages.period);
    let period_s = sample_log_range(&mut period_rng, period_range_s);
    let mut pole_rng = rng_for(seed, path, stages.pole);
    let tilt_rad = sample_spin_tilt(&mut pole_rng, tilt_range_rad);
    let azimuth_rad = pole_rng.random_range(0.0..std::f64::consts::TAU);
    let (sin_azimuth, cos_azimuth) = azimuth_rad.sin_cos();
    let mut phase_rng = rng_for(seed, path, stages.phase);
    let direction = if phase_rng.random_bool(retrograde_probability) {
        -1.0
    } else {
        1.0
    };
    SpinState {
        pole_system: [
            tilt_rad.sin() * cos_azimuth,
            tilt_rad.sin() * sin_azimuth,
            tilt_rad.cos(),
        ],
        angular_speed_rad_s: direction * std::f64::consts::TAU / period_s,
        phase_at_epoch_rad: phase_rng.random_range(0.0..std::f64::consts::TAU),
    }
}

fn sample_spin_tilt(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    let span_rad = range.max - range.min;
    if span_rad <= 0.0 {
        return range.min;
    }

    if rng.random_bool(SPIN_TILT_ISOTROPIC_OUTLIER_PROBABILITY) {
        // Rare outliers are distributed uniformly over solid angle, not tilt angle.
        let min_cosine = range.max.cos();
        let max_cosine = range.min.cos();
        return rng.random_range(min_cosine..=max_cosine).acos();
    }

    // Model ordinary spin-axis scatter as two small, independent angular offsets
    // from the ecliptic normal. The resulting Rayleigh tilt is truncated to the
    // configured support while retaining the intended distribution shape.
    let max_cdf = -(-0.5 * (span_rad / SPIN_TILT_SIGMA_RAD).powi(2)).exp_m1();
    if max_cdf == 0.0 {
        return range.min;
    }
    let sample_cdf = rng.random::<f64>() * max_cdf;
    let offset_rad = (SPIN_TILT_SIGMA_RAD * (-2.0 * (1.0 - sample_cdf).ln()).sqrt()).min(span_rad);
    range.min + offset_rad
}

fn star_path(index: u8) -> BodyPath {
    if index == 0 {
        BodyPath::Star
    } else {
        BodyPath::StarCompanion { index }
    }
}

fn star_id(system: SystemId, index: u8) -> BodyId {
    if index == 0 {
        BodyId::star(system)
    } else {
        BodyId::star_companion(system, index)
    }
}

fn sample_profiled_count(rng: &mut ChaCha8Rng, range: CountRange, probabilities: [f64; 3]) -> u8 {
    let total: f64 = (range.min..=range.max)
        .map(|count| probabilities[usize::from(count - 1)])
        .sum();
    if total <= 0.0 {
        return sample_count(rng, range);
    }
    let mut draw = rng.random_range(0.0..total);
    for count in range.min..=range.max {
        let probability = probabilities[usize::from(count - 1)];
        if draw < probability {
            return count;
        }
        draw -= probability;
    }
    range.max
}

fn generate_stars(
    seed: u64,
    system_id: SystemId,
    star_count: u8,
    settings: &ResolvedGenerationConfig,
) -> Result<
    (
        Vec<OrbitalFrameRecord>,
        Vec<BodyRecord>,
        Option<OrbitalFrameId>,
    ),
    GenerationError,
> {
    let mut stars = Vec::with_capacity(usize::from(star_count));
    for index in 0..star_count {
        let path = star_path(index);
        let mut physical_rng = rng_for(seed, path, GenerationStage::StarPhysical);
        let mass_kg = sample_log_range(&mut physical_rng, settings.star_mass_kg);
        let mut radius_multiplier_rng = rng_for(seed, path, GenerationStage::StarRadiusMultiplier);
        let radius_multiplier =
            sample_log_range(&mut radius_multiplier_rng, settings.star_radius_multiplier);
        let mut luminosity_multiplier_rng =
            rng_for(seed, path, GenerationStage::StarLuminosityMultiplier);
        let luminosity_multiplier = sample_log_range(
            &mut luminosity_multiplier_rng,
            settings.star_luminosity_multiplier,
        );
        let radius_m = SOLAR_RADIUS_M * (mass_kg / SOLAR_MASS_KG).powf(0.8) * radius_multiplier;
        let luminosity_w =
            SOLAR_LUMINOSITY_W * (mass_kg / SOLAR_MASS_KG).powf(3.5) * luminosity_multiplier;
        ensure_positive_finite("star radius", radius_m)?;
        ensure_positive_finite("stellar luminosity", luminosity_w)?;
        ensure_body_values(mass_kg, radius_m)?;
        let spin = generate_spin(
            seed,
            path,
            SpinStages {
                period: GenerationStage::StarSpinPeriod,
                pole: GenerationStage::StarSpinPole,
                phase: GenerationStage::StarSpinPhase,
            },
            settings.star_spin_period_s,
            settings.body_spin_tilt_rad,
            0.02,
        );
        stars.push(BodyRecord {
            id: star_id(system_id, index),
            parent: None,
            parent_frame: None,
            kind: BodyKind::Star,
            mass_kg,
            radius_m,
            luminosity_w: Some(luminosity_w),
            luminosity_is_override: false,
            radius_is_override: false,
            mass_is_override: false,
            spin,
            spin_is_override: false,
            orbit: None,
            orbit_is_override: false,
        });
    }
    let total_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
    ensure_positive_finite("total stellar mass", total_mass_kg)?;
    if star_count == 1 {
        return Ok((Vec::new(), stars, None));
    }

    let root_id = OrbitalFrameId {
        system: system_id,
        index: 0,
    };
    let mut frames = vec![OrbitalFrameRecord {
        id: root_id,
        parent_frame: None,
        mass_kg: total_mass_kg,
        relative_orbit: None,
        relative_orbit_is_override: false,
        orbit: None,
        orbit_is_override: false,
    }];
    if star_count == 2 {
        let relative = generate_pair_orbit(seed, root_id.index, settings, false, total_mass_kg)?;
        let (first, remainder) = stars.split_at_mut(1);
        assign_pair_components(&mut first[0], &mut remainder[0], root_id, relative)?;
        frames[0].relative_orbit = Some(relative);
        return Ok((frames, stars, Some(root_id)));
    }

    let inner_mass_kg = stars[0].mass_kg + stars[1].mass_kg;
    let inner_id = OrbitalFrameId {
        system: system_id,
        index: 1,
    };
    let outer_relative = generate_pair_orbit(seed, root_id.index, settings, true, total_mass_kg)?;
    let (inner_orbit, tertiary_orbit) =
        split_pair_orbit(outer_relative, inner_mass_kg, stars[2].mass_kg, false)?;
    frames.push(OrbitalFrameRecord {
        id: inner_id,
        parent_frame: Some(root_id),
        mass_kg: inner_mass_kg,
        relative_orbit: None,
        relative_orbit_is_override: false,
        orbit: Some(inner_orbit),
        orbit_is_override: false,
    });
    frames[0].relative_orbit = Some(outer_relative);
    stars[2].parent_frame = Some(root_id);
    stars[2].orbit = Some(tertiary_orbit);

    let inner_relative = generate_pair_orbit(seed, inner_id.index, settings, false, inner_mass_kg)?;
    let (first, remainder) = stars.split_at_mut(1);
    assign_pair_components(&mut first[0], &mut remainder[0], inner_id, inner_relative)?;
    frames[1].relative_orbit = Some(inner_relative);
    Ok((frames, stars, Some(inner_id)))
}

fn generate_pair_orbit(
    seed: u64,
    frame_index: u8,
    settings: &ResolvedGenerationConfig,
    outer_companion: bool,
    pair_mass_kg: f64,
) -> Result<OrbitElements, GenerationError> {
    let frame = OrbitalFrameId {
        system: SystemId(0),
        index: frame_index,
    };
    let mut shape_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitShape);
    let separation_range = if outer_companion {
        settings.outer_companion_separation_m
    } else {
        settings.binary_separation_m
    };
    let separation_m = sample_log_range(&mut shape_rng, separation_range);
    let eccentricity = sample_range(&mut shape_rng, settings.planet_eccentricity);
    let mut orientation_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitOrientation);
    let inclination_rad = sample_range(&mut orientation_rng, settings.planet_inclination_rad);
    let longitude_ascending_node_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
    let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
    let mut phase_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitPhase);
    let mean_anomaly_at_epoch_rad = phase_rng.random_range(0.0..std::f64::consts::TAU);
    let rate = kepler_mean_motion(separation_m, pair_mass_kg);
    ensure_positive_finite("stellar mean motion", rate)?;
    Ok(orbit_elements(
        separation_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        argument_of_periapsis_rad,
        mean_anomaly_at_epoch_rad,
        None,
    ))
}

fn assign_pair_components(
    first: &mut BodyRecord,
    second: &mut BodyRecord,
    frame_id: OrbitalFrameId,
    relative: OrbitElements,
) -> Result<(), GenerationError> {
    let (first_orbit, second_orbit) =
        split_pair_orbit(relative, first.mass_kg, second.mass_kg, false)?;
    first.parent_frame = Some(frame_id);
    first.orbit = Some(first_orbit);
    second.parent_frame = Some(frame_id);
    second.orbit = Some(second_orbit);
    Ok(())
}

fn split_pair_orbit(
    relative: OrbitElements,
    first_mass_kg: f64,
    second_mass_kg: f64,
    first_positive: bool,
) -> Result<(OrbitElements, OrbitElements), GenerationError> {
    let total_mass_kg = first_mass_kg + second_mass_kg;
    let mean_motion_rad_s = relative.mean_motion_for_total_mass(total_mass_kg);
    if !mean_motion_rad_s.is_finite()
        || !(MIN_AUTHORED_ORBITAL_RATE_RAD_S..=MAX_AUTHORED_ORBITAL_RATE_RAD_S)
            .contains(&mean_motion_rad_s)
    {
        return Err(GenerationError::InvalidDerivedValue(
            "barycentric orbital mean motion",
        ));
    }
    let mut first = relative;
    first.semi_major_axis_m = relative.semi_major_axis_m * second_mass_kg / total_mass_kg;
    first.argument_of_periapsis_rad += if first_positive {
        0.0
    } else {
        std::f64::consts::PI
    };
    first.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    let mut second = relative;
    second.semi_major_axis_m = relative.semi_major_axis_m * first_mass_kg / total_mass_kg;
    second.argument_of_periapsis_rad += if first_positive {
        std::f64::consts::PI
    } else {
        0.0
    };
    second.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    Ok((first, second))
}

fn kepler_mean_motion(semi_major_axis_m: f64, total_mass_kg: f64) -> f64 {
    (super::model::GRAVITATIONAL_CONSTANT * total_mass_kg / semi_major_axis_m.powi(3)).sqrt()
}

fn validate_generated_bodies(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<(), GenerationError> {
    for (index, frame) in frames.iter().enumerate() {
        ensure_positive_finite("orbital-frame mass", frame.mass_kg)?;
        if frame.orbit.is_some_and(|orbit| !orbit.is_valid()) {
            return Err(GenerationError::InvalidDerivedValue("orbital-frame orbit"));
        }
        let mut child_count = 0;
        let mut child_mass_kg = 0.0;
        for body in bodies
            .iter()
            .filter(|body| body.kind == BodyKind::Star && body.parent_frame == Some(frame.id))
        {
            child_count += 1;
            child_mass_kg += body.mass_kg;
        }
        for child_frame in frames
            .iter()
            .filter(|candidate| candidate.parent_frame == Some(frame.id))
        {
            child_count += 1;
            child_mass_kg += child_frame.mass_kg;
        }
        match (frame.relative_orbit, child_count) {
            (Some(relative_orbit), 2) => {
                if !relative_orbit.is_valid() {
                    return Err(GenerationError::InvalidDerivedValue(
                        "orbital-frame relative orbit",
                    ));
                }
                ensure_positive_finite(
                    "orbital-frame relative period",
                    relative_orbit.period_with_total_mass_s(frame.mass_kg),
                )?;
                let mass_error = (child_mass_kg - frame.mass_kg).abs() / frame.mass_kg;
                if !mass_error.is_finite() || mass_error > 1.0e-12 {
                    return Err(GenerationError::InvalidDerivedValue(
                        "orbital-frame child mass sum",
                    ));
                }
            }
            (None, 0) => {}
            _ => {
                return Err(GenerationError::InvalidDerivedValue(
                    "orbital-frame child pair",
                ));
            }
        }
        if let Some(parent_id) = frame.parent_frame {
            let parent = frames[..index]
                .iter()
                .find(|candidate| candidate.id == parent_id)
                .ok_or(GenerationError::InvalidDerivedValue("orbital-frame parent"))?;
            let orbit = frame
                .orbit
                .ok_or(GenerationError::InvalidDerivedValue("orbital-frame orbit"))?;
            ensure_positive_finite(
                "orbital-frame period",
                orbit.period_with_total_mass_s(parent.mass_kg),
            )?;
        } else if frame.orbit.is_some() {
            return Err(GenerationError::InvalidDerivedValue(
                "root orbital-frame orbit",
            ));
        }
    }

    for body in bodies {
        ensure_positive_finite("body mass", body.mass_kg)?;
        ensure_positive_finite("body radius", body.radius_m)?;
        ensure_positive_finite("surface gravity", body.surface_gravity_m_s2())?;
        if !body.spin.is_valid() {
            return Err(GenerationError::InvalidDerivedValue("body spin"));
        }
        if body.kind == BodyKind::Star {
            ensure_positive_finite("stellar luminosity", body.luminosity_w.unwrap_or(f64::NAN))?;
        } else if body.luminosity_w.is_some() {
            return Err(GenerationError::InvalidDerivedValue("non-star luminosity"));
        }
        if let Some(orbit) = body.orbit {
            if !orbit.is_valid() {
                return Err(GenerationError::InvalidDerivedValue("body orbit"));
            }
            ensure_positive_finite("semi-major axis", orbit.semi_major_axis_m)?;
            let period_s = match (body.parent, body.parent_frame) {
                (Some(parent_id), None) => {
                    let parent_mass_kg = bodies
                        .iter()
                        .find(|parent| parent.id == parent_id)
                        .map(|parent| parent.mass_kg)
                        .ok_or(GenerationError::InvalidDerivedValue("orbit parent mass"))?;
                    orbit.period_s(parent_mass_kg, body.mass_kg)
                }
                (None, Some(frame_id)) => {
                    let total_mass_kg = frames
                        .iter()
                        .find(|frame| frame.id == frame_id)
                        .map(|frame| {
                            frame.mass_kg
                                + if body.kind == BodyKind::Star {
                                    0.0
                                } else {
                                    body.mass_kg
                                }
                        })
                        .ok_or(GenerationError::InvalidDerivedValue("orbit frame mass"))?;
                    orbit.period_with_total_mass_s(total_mass_kg)
                }
                _ => return Err(GenerationError::InvalidDerivedValue("orbit parent")),
            };
            ensure_positive_finite("orbital period", period_s)?;
        } else if body.parent.is_some() || body.parent_frame.is_some() {
            return Err(GenerationError::InvalidDerivedValue(
                "body parent without orbit",
            ));
        }
    }
    Ok(())
}

fn generate_planet_orbits(seed: u64, count: u8, range: ValueRange) -> Vec<f64> {
    if count == 0 {
        return Vec::new();
    }

    let log_min = range.min.ln();
    let log_span = range.max.ln() - range.min.ln();
    if count == 1 {
        let mut rng = rng_for(
            seed,
            BodyPath::Planet { index: 0 },
            GenerationStage::PlanetOrbitAxis,
        );
        return vec![sample_log_range(&mut rng, range)];
    }

    let log_step = log_span / (f64::from(count) + 1.0);
    (0..count)
        .map(|index| {
            let mut rng = rng_for(
                seed,
                BodyPath::Planet { index },
                GenerationStage::PlanetOrbitAxis,
            );
            let jitter =
                rng.random_range(-PLANET_ORBIT_JITTER_FRACTION..=PLANET_ORBIT_JITTER_FRACTION);
            (log_min + (f64::from(index) + 1.0 + jitter) * log_step).exp()
        })
        .collect()
}

fn stable_moon_orbit_bounds(
    planet: &BodyRecord,
    star_mass_kg: f64,
    config: &ResolvedGenerationConfig,
) -> Option<MoonOrbitBounds> {
    let planet_orbit = planet.orbit?;
    let planet_periapsis_m = planet_orbit.semi_major_axis_m * (1.0 - planet_orbit.eccentricity);
    let hill_radius_m = planet_periapsis_m * (planet.mass_kg / (3.0 * star_mass_kg)).cbrt();
    let physical_inner_m =
        (MOON_ROCHE_FACTOR * planet.radius_m).max(MOON_CLEARANCE_FACTOR * config.moon_radius_m.max);
    let physical_outer_m = MOON_STABLE_HILL_FRACTION * hill_radius_m;
    let inner_m = physical_inner_m / (1.0 - config.moon_eccentricity.max);
    let outer_m = physical_outer_m / (1.0 + config.moon_eccentricity.max);
    (inner_m.is_finite() && outer_m.is_finite() && outer_m > inner_m)
        .then_some(MoonOrbitBounds { inner_m, outer_m })
}

fn moon_capacity(bounds: MoonOrbitBounds, max_eccentricity: f64) -> u8 {
    let log_span = bounds.outer_m.ln() - bounds.inner_m.ln();
    let minimum_axis_ratio =
        MOON_SPACING_RATIO * (1.0 + max_eccentricity) / (1.0 - max_eccentricity);
    (1..=MAX_MOONS_PER_PLANET)
        .take_while(|count| {
            let log_step = log_span / (f64::from(*count) + 1.0);
            0.8 * log_step >= minimum_axis_ratio.ln()
        })
        .last()
        .unwrap_or(0)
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

fn moon_orbit_axis(
    bounds: MoonOrbitBounds,
    count: u8,
    moon_index: u8,
    rng: &mut ChaCha8Rng,
) -> f64 {
    let log_min = bounds.inner_m.ln();
    let log_step = (bounds.outer_m.ln() - bounds.inner_m.ln()) / (f64::from(count) + 1.0);
    let jitter = rng.random_range(-PLANET_ORBIT_JITTER_FRACTION..=PLANET_ORBIT_JITTER_FRACTION);
    (log_min + (f64::from(moon_index) + 1.0 + jitter) * log_step).exp()
}

fn orbit_elements(
    semi_major_axis_m: f64,
    eccentricity: f64,
    inclination_rad: f64,
    longitude_ascending_node_rad: f64,
    argument_of_periapsis_rad: f64,
    mean_anomaly_at_epoch_rad: f64,
    mean_motion_override_rad_s: Option<f64>,
) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        argument_of_periapsis_rad,
        mean_anomaly_at_epoch_rad,
        mean_motion_override_rad_s,
    }
}

fn mass_from_radius_and_density(radius_m: f64, density_kg_m3: f64) -> f64 {
    (4.0 / 3.0) * std::f64::consts::PI * radius_m.powi(3) * density_kg_m3
}

fn ensure_positive_finite(name: &'static str, value: f64) -> Result<(), GenerationError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(GenerationError::InvalidDerivedValue(name))
    }
}

fn ensure_body_values(mass_kg: f64, radius_m: f64) -> Result<(), GenerationError> {
    if mass_kg.is_finite()
        && (0.0..=MAX_BODY_MASS_KG).contains(&mass_kg)
        && radius_m.is_finite()
        && (MIN_BODY_RADIUS_M..=MAX_BODY_RADIUS_M).contains(&radius_m)
        && (GRAVITATIONAL_CONSTANT * mass_kg / radius_m.powi(2)).is_finite()
        && GRAVITATIONAL_CONSTANT * mass_kg / radius_m.powi(2) > 0.0
    {
        Ok(())
    } else {
        Err(GenerationError::InvalidDerivedValue(
            "safe body mass/radius",
        ))
    }
}

fn sample_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

fn sample_log_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    (rng.random_range(range.min.ln()..=range.max.ln())).exp()
}

fn sample_count(rng: &mut ChaCha8Rng, range: CountRange) -> u8 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

fn rng_for(seed: u64, path: BodyPath, stage: GenerationStage) -> ChaCha8Rng {
    let path_key = match path {
        BodyPath::Star => 0,
        BodyPath::StarCompanion { index } => (3_u64 << 32) | u64::from(index),
        BodyPath::Planet { index } => (1_u64 << 32) | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => (2_u64 << 32) | (u64::from(planet_index) << 16) | u64::from(moon_index),
    };
    rng_for_key(seed, path_key, stage)
}

fn rng_for_frame(seed: u64, frame: OrbitalFrameId, stage: GenerationStage) -> ChaCha8Rng {
    rng_for_key(seed, (4_u64 << 32) | u64::from(frame.index), stage)
}

fn rng_for_key(seed: u64, path_key: u64, stage: GenerationStage) -> ChaCha8Rng {
    let seed_bytes = seed.to_le_bytes();
    let mut expanded_seed = [0_u8; 32];
    for chunk in expanded_seed.chunks_exact_mut(seed_bytes.len()) {
        chunk.copy_from_slice(&seed_bytes);
    }

    let stream = (u64::from(stage as u8) << 56) | path_key;
    let mut rng = ChaCha8Rng::from_seed(expanded_seed);
    rng.set_stream(stream);
    rng
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_stable_and_independent_by_stage_and_body_path() {
        let mut first = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        let first_sample: u64 = first.random();

        let mut unrelated = rng_for(
            42,
            BodyPath::Moon {
                planet_index: 1,
                moon_index: 0,
            },
            GenerationStage::MoonPhysical,
        );
        let _: u64 = unrelated.random();

        let mut repeated = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        assert_eq!(first_sample, repeated.random::<u64>());

        let mut other_stage = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetPhysical,
        );
        assert_ne!(first_sample, other_stage.random::<u64>());
    }
}
