use rand::RngExt;

use super::super::model::{
    BodyPath, BodyRecord, RING_CROSSING_MINOR_MOON_INDEX, RING_EMBEDDED_MINOR_MOON_INDEX,
    RING_FAST_ENCOUNTER_MINOR_MOON_INDEX, RING_RETROGRADE_MINOR_MOON_INDEX,
    ResolvedGenerationConfig, RingGenerationOutcome, SystemId,
};
use super::GenerationError;
use super::minor_moons::generate_minor_moon;
use super::orbit_layout::{self, orbit_elements};
use super::random::{GenerationStage, rng_for};

const FAST_ENCOUNTER_PERIAPSIS_RING_FRACTION: f64 = 0.28;
const FAST_ENCOUNTER_APOAPSIS_STABLE_FRACTION: f64 = 0.90;
const FAST_ENCOUNTER_MINIMUM_ECCENTRICITY: f64 = 0.25;
const RETROGRADE_ORBIT_RING_FRACTION: f64 = 0.92;

pub(super) fn generate_ring_crossing_specimen(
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

pub(super) fn generate_ring_embedded_specimen(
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

pub(super) fn generate_ring_fast_encounter_specimen(
    seed: u64,
    system_id: SystemId,
    planet_index: u8,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return Err(GenerationError::ForcedRingFastEncounterUnavailable { host: host.id });
    };

    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let periapsis_m =
        profile.inner_radius_m + FAST_ENCOUNTER_PERIAPSIS_RING_FRACTION * ring_width_m;
    let apoapsis_m = profile.outer_radius_m
        + FAST_ENCOUNTER_APOAPSIS_STABLE_FRACTION
            * (profile.stable_outer_bound_m - profile.outer_radius_m);
    let eccentricity = (apoapsis_m - periapsis_m) / (apoapsis_m + periapsis_m);
    let semi_major_axis_m = 0.5 * (periapsis_m + apoapsis_m);
    if !ring_width_m.is_finite()
        || ring_width_m <= 0.0
        || !periapsis_m.is_finite()
        || periapsis_m <= host.radius_m
        || periapsis_m >= profile.outer_radius_m
        || !apoapsis_m.is_finite()
        || apoapsis_m <= periapsis_m
        || apoapsis_m > profile.stable_outer_bound_m
        || !eccentricity.is_finite()
        || eccentricity < FAST_ENCOUNTER_MINIMUM_ECCENTRICITY
        || !semi_major_axis_m.is_finite()
    {
        return Err(GenerationError::ForcedRingFastEncounterUnavailable { host: host.id });
    }

    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: RING_FAST_ENCOUNTER_MINOR_MOON_INDEX,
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
            "ring fast-encounter orbital plane",
        ))?;
    let orbit = orbit_elements(
        semi_major_axis_m,
        eccentricity,
        inclination_rad,
        longitude_ascending_node_rad,
        0.0,
        0.0,
        None,
    );
    generate_minor_moon(
        seed,
        system_id,
        planet_index,
        RING_FAST_ENCOUNTER_MINOR_MOON_INDEX,
        host,
        orbit,
        settings,
    )
}

pub(super) fn generate_ring_retrograde_specimen(
    seed: u64,
    system_id: SystemId,
    planet_index: u8,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return Err(GenerationError::ForcedRingRetrogradeUnavailable { host: host.id });
    };

    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let semi_major_axis_m = profile.inner_radius_m + RETROGRADE_ORBIT_RING_FRACTION * ring_width_m;
    if !ring_width_m.is_finite()
        || ring_width_m <= 0.0
        || !semi_major_axis_m.is_finite()
        || semi_major_axis_m <= host.radius_m
        || semi_major_axis_m >= profile.stable_outer_bound_m
    {
        return Err(GenerationError::ForcedRingRetrogradeUnavailable { host: host.id });
    }

    let path = BodyPath::MinorMoon {
        planet_index,
        minor_index: RING_RETROGRADE_MINOR_MOON_INDEX,
    };
    let (inclination_rad, longitude_ascending_node_rad) =
        orbit_layout::retrograde_orbit_plane(host.spin.pole_system).ok_or(
            GenerationError::InvalidDerivedValue("ring-retrograde orbital plane"),
        )?;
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
        RING_RETROGRADE_MINOR_MOON_INDEX,
        host,
        orbit,
        settings,
    )
}
