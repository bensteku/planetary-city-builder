use rand::RngExt;

use super::super::model::{
    BodyPath, BodyRecord, MinorMoonOrbitClass, OrbitElements, ResolvedGenerationConfig,
    RingGenerationOutcome, ValueRange,
};
use super::GenerationError;
use super::orbit_layout::{self, MoonOrbitBounds, orbit_elements};
use super::orbit_limits;
use super::physical::ensure_positive_finite;
use super::random::{GenerationStage, rng_for, sample_range};

const REGULAR_STABLE_HILL_FRACTION: f64 = 0.3;
const IRREGULAR_PROGRADE_STABLE_HILL_FRACTION: f64 = 0.4;
const IRREGULAR_RETROGRADE_STABLE_HILL_FRACTION: f64 = 0.55;
const RING_ORBIT_EDGE_CLEARANCE_FRACTION: f64 = 0.9;

pub(super) struct MinorMoonOrbitRequest<'a> {
    pub(super) seed: u64,
    pub(super) planet_index: u8,
    pub(super) minor_index: u8,
    pub(super) count: u8,
    pub(super) host: &'a BodyRecord,
    pub(super) stellar_mass_kg: f64,
    pub(super) class: MinorMoonOrbitClass,
    pub(super) ring_orbit: Option<RingPlaneOrbit>,
    pub(super) settings: &'a ResolvedGenerationConfig,
}

#[derive(Clone, Copy)]
pub(super) struct RingPlaneOrbit {
    pub(super) semi_major_axis_m: f64,
    pub(super) ring_inner_radius_m: f64,
    pub(super) ring_outer_radius_m: f64,
    pub(super) tilt_std_dev_rad: f64,
}

pub(super) fn embedded_ring_band(
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> Option<MoonOrbitBounds> {
    let profile = match host.ring_generation.as_ref()? {
        RingGenerationOutcome::Generated { profile, .. } => profile,
        _ => return None,
    };
    let bounds = orbit_bounds(
        host,
        stellar_mass_kg,
        settings,
        settings.minor_moons.cold_eccentricity.max,
        REGULAR_STABLE_HILL_FRACTION,
    )?;
    let inner_m = profile.inner_radius_m.max(bounds.inner_m);
    let outer_m = profile.outer_radius_m.min(bounds.outer_m);
    (inner_m.is_finite() && outer_m.is_finite() && outer_m > inner_m)
        .then_some(MoonOrbitBounds { inner_m, outer_m })
}

pub(super) fn ring_plane_bounds(
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> Option<MoonOrbitBounds> {
    orbit_bounds(
        host,
        stellar_mass_kg,
        settings,
        settings.minor_moons.cold_eccentricity.max,
        REGULAR_STABLE_HILL_FRACTION,
    )
}

pub(super) fn irregular_orbits_available(
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
) -> bool {
    orbit_bounds(
        host,
        stellar_mass_kg,
        settings,
        settings.minor_moons.high_eccentricity.max,
        IRREGULAR_PROGRADE_STABLE_HILL_FRACTION,
    )
    .is_some()
}

pub(super) fn minor_orbit(
    request: MinorMoonOrbitRequest<'_>,
) -> Result<OrbitElements, GenerationError> {
    let MinorMoonOrbitRequest {
        seed,
        planet_index,
        minor_index,
        count,
        host,
        stellar_mass_kg,
        class,
        ring_orbit,
        settings,
    } = request;
    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: u16::from(minor_index),
    };
    let is_irregular = class == MinorMoonOrbitClass::Irregular;
    let mut shape_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitShape);
    let eccentricity_range = if is_irregular {
        settings.minor_moons.high_eccentricity
    } else {
        settings.minor_moons.cold_eccentricity
    };
    let eccentricity = if class == MinorMoonOrbitClass::RingPlane {
        if let Some(ring_orbit) = ring_orbit {
            let maximum_embedded_eccentricity = ((ring_orbit.semi_major_axis_m
                - ring_orbit.ring_inner_radius_m)
                / ring_orbit.semi_major_axis_m)
                .min(
                    (ring_orbit.ring_outer_radius_m - ring_orbit.semi_major_axis_m)
                        / ring_orbit.semi_major_axis_m,
                )
                .max(0.0)
                * RING_ORBIT_EDGE_CLEARANCE_FRACTION;
            let maximum_eccentricity = eccentricity_range.max.min(maximum_embedded_eccentricity);
            let minimum_eccentricity = eccentricity_range.min.min(maximum_eccentricity);
            sample_range(
                &mut shape_rng,
                ValueRange::new(minimum_eccentricity, maximum_eccentricity),
            )
        } else {
            sample_range(&mut shape_rng, eccentricity_range)
        }
    } else {
        sample_range(&mut shape_rng, eccentricity_range)
    };

    let mut plane_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPlane);
    let (inclination_rad, longitude_ascending_node_rad, retrograde) = match class {
        MinorMoonOrbitClass::RingPlane => {
            let tilt_std_dev_rad = ring_orbit
                .map_or(settings.minor_moons.ring_plane_tilt_std_dev_rad, |orbit| {
                    orbit.tilt_std_dev_rad
                });
            let (inclination, node) = orbit_layout::sample_minor_moon_orbit_plane(
                host.spin.pole_system,
                &mut plane_rng,
                tilt_std_dev_rad,
                0.0,
            )
            .ok_or(GenerationError::InvalidDerivedValue(
                "ring-plane minor moon orbit",
            ))?;
            (inclination, node, false)
        }
        MinorMoonOrbitClass::Regular => {
            let (inclination, node) = orbit_layout::sample_minor_moon_orbit_plane(
                host.spin.pole_system,
                &mut plane_rng,
                settings.minor_moons.orbital_plane_tilt_std_dev_rad,
                0.0,
            )
            .ok_or(GenerationError::InvalidDerivedValue(
                "regular minor moon orbit",
            ))?;
            (inclination, node, false)
        }
        MinorMoonOrbitClass::Irregular => {
            let retrograde = plane_rng.random_bool(0.70);
            let tilt_range = if retrograde {
                ValueRange::new(120.0_f64.to_radians(), 170.0_f64.to_radians())
            } else {
                ValueRange::new(35.0_f64.to_radians(), 60.0_f64.to_radians())
            };
            let tilt = sample_range(&mut plane_rng, tilt_range);
            let (inclination, node) = orbit_layout::sample_minor_moon_plane_at_tilt(
                host.spin.pole_system,
                &mut plane_rng,
                tilt,
            )
            .ok_or(GenerationError::InvalidDerivedValue(
                "irregular minor moon orbit",
            ))?;
            (inclination, node, retrograde)
        }
    };

    let hill_fraction = match class {
        MinorMoonOrbitClass::Irregular if retrograde => IRREGULAR_RETROGRADE_STABLE_HILL_FRACTION,
        MinorMoonOrbitClass::Irregular => IRREGULAR_PROGRADE_STABLE_HILL_FRACTION,
        MinorMoonOrbitClass::RingPlane | MinorMoonOrbitClass::Regular => {
            REGULAR_STABLE_HILL_FRACTION
        }
    };
    let bounds = orbit_bounds(host, stellar_mass_kg, settings, eccentricity, hill_fraction).ok_or(
        GenerationError::InvalidDerivedValue("minor moon stable orbit bounds"),
    )?;
    let semi_major_axis_m = if class == MinorMoonOrbitClass::RingPlane {
        ring_orbit
            .map(|orbit| orbit.semi_major_axis_m)
            .filter(|axis| *axis >= bounds.inner_m && *axis <= bounds.outer_m)
            .unwrap_or_else(|| sample_orbit_axis(bounds, count, minor_index))
    } else {
        sample_orbit_axis(bounds, count, minor_index)
    };
    let mut orientation_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitOrientation);
    let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
    let mut phase_rng = rng_for(seed, path, GenerationStage::MinorMoonOrbitPhase);
    let orbit = orbit_elements(
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        argument_of_periapsis_rad,
        phase_rng.random_range(0.0..std::f64::consts::TAU),
        None,
    );
    ensure_positive_finite("minor moon semi-major axis", orbit.semi_major_axis_m)?;
    Ok(orbit)
}

fn orbit_bounds(
    host: &BodyRecord,
    stellar_mass_kg: f64,
    settings: &ResolvedGenerationConfig,
    eccentricity_limit: f64,
    hill_fraction: f64,
) -> Option<MoonOrbitBounds> {
    let host_orbit = host.orbit?;
    let hill_radius = orbit_limits::hill_radius_m(host_orbit, host.mass_kg, stellar_mass_kg)?;
    let roche_radius = orbit_limits::fluid_roche_radius_m(
        host.mass_kg,
        host.radius_m,
        settings.minor_moons.density_kg_m3.min,
    )?;
    let physical_inner = roche_radius.max(host.radius_m + 3.0 * settings.minor_moons.radius_m.max);
    let inner_axis = physical_inner / (1.0 - eccentricity_limit);
    let outer_axis = hill_fraction * hill_radius / (1.0 + eccentricity_limit);
    (inner_axis.is_finite() && outer_axis.is_finite() && outer_axis > inner_axis).then_some(
        MoonOrbitBounds {
            inner_m: inner_axis,
            outer_m: outer_axis,
        },
    )
}

fn sample_orbit_axis(bounds: MoonOrbitBounds, count: u8, index: u8) -> f64 {
    let fraction = (f64::from(index) + 1.0) / (f64::from(count) + 1.0);
    (bounds.inner_m.ln() + (bounds.outer_m.ln() - bounds.inner_m.ln()) * fraction).exp()
}
