use bevy::math::DVec3;
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::super::model::{
    BodyKind, BodyPath, BodyRecord, EARTH_RADIUS_M, OrbitElements, ResolvedGenerationConfig,
    RingGenerationOutcome, ValueRange,
};
use super::physical::mass_from_radius_and_density;
use super::random::{GenerationStage, rng_for, sample_log_range};

const PLANET_ORBIT_JITTER_FRACTION: f64 = 0.1;
const MOON_ORBIT_JITTER_FRACTION: f64 = 0.05;
/// Existing conservative floor for moon orbits; material-specific fluid Roche limits
/// are available through the shared orbit_limits helpers for future population work.
const MOON_MIN_INNER_RADIUS_FACTOR: f64 = 2.5;
const MOON_CLEARANCE_FACTOR: f64 = 3.0;
/// Keep the largest allowed major moon's approximate gravitational zone clear of dense rings.
const MOON_RING_CLEARANCE_HILL_RADII: f64 = 3.0;
const MOON_ORBIT_PLANE_TILT_STD_DEV_RAD: f64 = 2.5_f64.to_radians();

#[derive(Clone, Copy)]
pub(super) struct MoonOrbitBounds {
    pub(super) inner_m: f64,
    pub(super) outer_m: f64,
}
pub(super) fn generate_planet_orbits(seed: u64, count: u8, range: ValueRange) -> Vec<f64> {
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

pub(super) fn stable_moon_orbit_bounds(
    planet: &BodyRecord,
    star_mass_kg: f64,
    config: &ResolvedGenerationConfig,
) -> Option<MoonOrbitBounds> {
    let planet_orbit = planet.orbit?;
    let hill_radius_m =
        super::orbit_limits::hill_radius_m(planet_orbit, planet.mass_kg, star_mass_kg)?;
    let moon_settings = match planet.kind {
        BodyKind::GasGiant => config.major_moons.gas_giant_moon_mass_kg,
        BodyKind::RockyPlanet => config.major_moons.rocky_moon_mass_kg,
        _ => return None,
    };
    let maximum_density_kg_m3 = config
        .major_moons
        .icy_density_kg_m3
        .max
        .max(config.major_moons.rocky_density_kg_m3.max);
    let minimum_density_kg_m3 = config
        .major_moons
        .icy_density_kg_m3
        .min
        .min(config.major_moons.rocky_density_kg_m3.min);
    let maximum_supported_mass_kg = moon_settings.max.min(mass_from_radius_and_density(
        MAX_MAJOR_MOON_RADIUS_M,
        maximum_density_kg_m3,
    ));
    if maximum_supported_mass_kg <= 0.0 {
        return None;
    }
    let maximum_supported_radius_m = super::physical::radius_from_mass_and_density(
        maximum_supported_mass_kg,
        minimum_density_kg_m3,
    )
    .min(MAX_MAJOR_MOON_RADIUS_M);
    let mut physical_inner_m = (MOON_MIN_INNER_RADIUS_FACTOR * planet.radius_m)
        .max(MOON_CLEARANCE_FACTOR * maximum_supported_radius_m);
    if let Some(RingGenerationOutcome::Generated { profile, .. }) = &planet.ring_generation {
        // Ring gaps are visual structure, not dynamically cleared corridors. Keep the
        // full dense annulus outside the most massive supported moon's periapsis Hill zone.
        let moon_hill_fraction =
            super::orbit_limits::hill_radius_fraction(maximum_supported_mass_kg, planet.mass_kg)?;
        let ring_clearance_factor = 1.0 - MOON_RING_CLEARANCE_HILL_RADII * moon_hill_fraction;
        if !ring_clearance_factor.is_finite() || ring_clearance_factor <= 0.0 {
            return None;
        }
        physical_inner_m = physical_inner_m.max(profile.outer_radius_m / ring_clearance_factor);
    }
    let physical_outer_m = super::orbit_limits::stable_hill_outer_radius_m(hill_radius_m)?;
    let inner_m = physical_inner_m / (1.0 - config.moon_eccentricity.max);
    let outer_m = physical_outer_m / (1.0 + config.moon_eccentricity.max);
    (inner_m.is_finite() && outer_m.is_finite() && outer_m > inner_m)
        .then_some(MoonOrbitBounds { inner_m, outer_m })
}

const MAX_MAJOR_MOON_RADIUS_M: f64 = 0.5 * EARTH_RADIUS_M;

pub(super) fn moon_orbit_axis(
    bounds: MoonOrbitBounds,
    count: u8,
    moon_index: u8,
    rng: &mut ChaCha8Rng,
) -> f64 {
    let log_min = bounds.inner_m.ln();
    let log_step = (bounds.outer_m.ln() - bounds.inner_m.ln()) / (f64::from(count) + 1.0);
    let jitter = rng.random_range(-MOON_ORBIT_JITTER_FRACTION..=MOON_ORBIT_JITTER_FRACTION);
    (log_min + (f64::from(moon_index) + 1.0 + jitter) * log_step).exp()
}

/// Sample a regular satellite orbit normal with Gaussian angular offsets around the host equator.
/// Each tangent-plane component has zero mean and a 2.5-degree standard deviation.
pub(super) fn sample_moon_orbit_plane(
    host_spin_pole_system: [f64; 3],
    rng: &mut ChaCha8Rng,
) -> Option<(f64, f64)> {
    sample_orbit_plane_near_host_equator(
        host_spin_pole_system,
        rng,
        MOON_ORBIT_PLANE_TILT_STD_DEV_RAD,
        0.0,
    )
}

pub(super) fn sample_minor_moon_orbit_plane(
    host_spin_pole_system: [f64; 3],
    rng: &mut ChaCha8Rng,
    tilt_std_dev_rad: f64,
    minimum_tilt_rad: f64,
) -> Option<(f64, f64)> {
    sample_orbit_plane_near_host_equator(
        host_spin_pole_system,
        rng,
        tilt_std_dev_rad,
        minimum_tilt_rad,
    )
}

pub(super) fn sample_minor_moon_plane_at_tilt(
    host_spin_pole_system: [f64; 3],
    rng: &mut ChaCha8Rng,
    tilt_rad: f64,
) -> Option<(f64, f64)> {
    if !tilt_rad.is_finite() || !(0.0..=std::f64::consts::PI).contains(&tilt_rad) {
        return None;
    }
    let host_pole = DVec3::from_array(host_spin_pole_system).try_normalize()?;
    let reference = if host_pole.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::X
    };
    let tangent_u = host_pole.cross(reference).try_normalize()?;
    let tangent_v = host_pole.cross(tangent_u).try_normalize()?;
    let azimuth = rng.random_range(0.0..std::f64::consts::TAU);
    let tangent = tangent_u * azimuth.cos() + tangent_v * azimuth.sin();
    let orbit_pole = (host_pole * tilt_rad.cos() + tangent * tilt_rad.sin()).try_normalize()?;
    orbital_plane_elements(orbit_pole)
}

pub(super) fn orbit_pole_system(inclination_rad: f64, longitude_ascending_node_rad: f64) -> DVec3 {
    let sin_inclination = inclination_rad.sin();
    DVec3::new(
        longitude_ascending_node_rad.sin() * sin_inclination,
        -longitude_ascending_node_rad.cos() * sin_inclination,
        inclination_rad.cos(),
    )
    .normalize_or_zero()
}

fn sample_orbit_plane_near_host_equator(
    host_spin_pole_system: [f64; 3],
    rng: &mut ChaCha8Rng,
    tilt_std_dev_rad: f64,
    minimum_tilt_rad: f64,
) -> Option<(f64, f64)> {
    if !tilt_std_dev_rad.is_finite()
        || tilt_std_dev_rad < 0.0
        || !minimum_tilt_rad.is_finite()
        || minimum_tilt_rad < 0.0
    {
        return None;
    }
    let host_pole = DVec3::from_array(host_spin_pole_system).try_normalize()?;
    let reference = if host_pole.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::X
    };
    let tangent_u = host_pole.cross(reference).try_normalize()?;
    let tangent_v = host_pole.cross(tangent_u).try_normalize()?;

    let gaussian_radius = (-2.0 * rng.random::<f64>().max(f64::MIN_POSITIVE).ln()).sqrt();
    let gaussian_angle = rng.random_range(0.0..std::f64::consts::TAU);
    let (sin_angle, cos_angle) = gaussian_angle.sin_cos();
    let offset_u = tilt_std_dev_rad * gaussian_radius * cos_angle;
    let offset_v = tilt_std_dev_rad * gaussian_radius * sin_angle;
    let tilt_vector = tangent_u * offset_u + tangent_v * offset_v;
    let sampled_tilt_rad = tilt_vector.length();
    let tilt_rad = sampled_tilt_rad.max(minimum_tilt_rad);
    let tilt_direction = if sampled_tilt_rad > f64::EPSILON {
        tilt_vector / sampled_tilt_rad
    } else {
        tangent_u
    };
    let orbit_pole =
        (host_pole * tilt_rad.cos() + tilt_direction * tilt_rad.sin()).try_normalize()?;

    orbital_plane_elements(orbit_pole)
}

fn orbital_plane_elements(orbit_pole: DVec3) -> Option<(f64, f64)> {
    let orbit_pole = orbit_pole.try_normalize()?;
    let inclination_rad = orbit_pole.z.clamp(-1.0, 1.0).acos();
    let longitude_ascending_node_rad = if inclination_rad.sin().abs() > 1.0e-12 {
        orbit_pole
            .x
            .atan2(-orbit_pole.y)
            .rem_euclid(std::f64::consts::TAU)
    } else {
        0.0
    };
    Some((inclination_rad, longitude_ascending_node_rad))
}

pub(super) fn orbit_elements(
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
