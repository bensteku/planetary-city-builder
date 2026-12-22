use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::super::model::{
    GRAVITATIONAL_CONSTANT, OrbitElements, OrbitalFrameId, ResolvedGenerationConfig, SystemId,
    ValueRange,
};
use super::GenerationError;
use super::orbit_layout::orbit_elements;
use super::physical::ensure_positive_finite;
use super::random::{
    GenerationStage, rng_for_frame, sample_eccentricity_power_law, sample_log_normal_range,
    sample_range,
};

pub(super) fn generate_pair_orbit(
    seed: u64,
    frame_index: u8,
    settings: &ResolvedGenerationConfig,
    outer_companion: bool,
    pair_mass_kg: f64,
    component_radius_sum_m: f64,
) -> Result<OrbitElements, GenerationError> {
    let frame = OrbitalFrameId {
        system: SystemId(0),
        index: frame_index,
    };
    let mut shape_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitShape);
    let mut orientation_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitOrientation);
    let mut phase_rng = rng_for_frame(seed, frame, GenerationStage::FrameOrbitPhase);
    generate_pair_orbit_from_rng(
        &mut shape_rng,
        &mut orientation_rng,
        &mut phase_rng,
        settings,
        outer_companion,
        pair_mass_kg,
        component_radius_sum_m,
    )
}

fn generate_pair_orbit_from_rng(
    shape_rng: &mut ChaCha8Rng,
    orientation_rng: &mut ChaCha8Rng,
    phase_rng: &mut ChaCha8Rng,
    settings: &ResolvedGenerationConfig,
    outer_companion: bool,
    pair_mass_kg: f64,
    component_radius_sum_m: f64,
) -> Result<OrbitElements, GenerationError> {
    let separation_range = if outer_companion {
        settings.outer_companion_separation_m
    } else {
        settings.binary_separation_m
    };
    let separation_m = sample_log_normal_range(
        shape_rng,
        separation_range,
        settings.stellar_orbits.semi_major_axis_log10_std_dev_dex,
    );
    let eccentricity_range = if outer_companion {
        settings.stellar_orbits.outer_companion_eccentricity
    } else {
        settings.stellar_orbits.binary_eccentricity
    };
    let eccentricity = sample_stellar_eccentricity(
        shape_rng,
        separation_m,
        pair_mass_kg,
        component_radius_sum_m,
        eccentricity_range,
        settings,
    )?;
    let inclination_rad = sample_range(shape_rng, settings.stellar_orbits.inclination_rad);
    let longitude_ascending_node_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
    let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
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

pub(super) fn generate_stable_hierarchical_orbits(
    seed: u64,
    inner_frame_index: u8,
    outer_frame_index: u8,
    settings: &ResolvedGenerationConfig,
    inner_mass_kg: f64,
    tertiary_mass_kg: f64,
    inner_radius_sum_m: f64,
) -> Result<(OrbitElements, OrbitElements), GenerationError> {
    let inner_frame = OrbitalFrameId {
        system: SystemId(0),
        index: inner_frame_index,
    };
    let outer_frame = OrbitalFrameId {
        system: SystemId(0),
        index: outer_frame_index,
    };
    let mut inner_shape_rng = rng_for_frame(seed, inner_frame, GenerationStage::FrameOrbitShape);
    let mut inner_orientation_rng =
        rng_for_frame(seed, inner_frame, GenerationStage::FrameOrbitOrientation);
    let mut inner_phase_rng = rng_for_frame(seed, inner_frame, GenerationStage::FrameOrbitPhase);
    let mut outer_shape_rng = rng_for_frame(seed, outer_frame, GenerationStage::FrameOrbitShape);
    let mut outer_orientation_rng =
        rng_for_frame(seed, outer_frame, GenerationStage::FrameOrbitOrientation);
    let mut outer_phase_rng = rng_for_frame(seed, outer_frame, GenerationStage::FrameOrbitPhase);

    for _ in 0..64 {
        let inner = generate_pair_orbit_from_rng(
            &mut inner_shape_rng,
            &mut inner_orientation_rng,
            &mut inner_phase_rng,
            settings,
            false,
            inner_mass_kg,
            inner_radius_sum_m,
        )?;
        for _ in 0..128 {
            let outer = generate_pair_orbit_from_rng(
                &mut outer_shape_rng,
                &mut outer_orientation_rng,
                &mut outer_phase_rng,
                settings,
                true,
                inner_mass_kg + tertiary_mass_kg,
                0.0,
            )?;
            let mutual_inclination_rad = mutual_inclination(inner, outer);
            let mass_ratio = tertiary_mass_kg / inner_mass_kg;
            let required_ratio =
                2.8 * (1.0 + mass_ratio).powf(0.4) * (1.0 + outer.eccentricity).powf(0.4)
                    / (1.0 - outer.eccentricity).powf(1.2)
                    * (1.0 - 0.3 * mutual_inclination_rad / std::f64::consts::PI)
                    * settings.stellar_orbits.hierarchy_safety_factor;
            if outer.semi_major_axis_m / inner.semi_major_axis_m >= required_ratio {
                return Ok((inner, outer));
            }
        }
    }
    Err(GenerationError::InvalidDerivedValue(
        "hierarchically stable stellar orbit",
    ))
}

fn sample_stellar_eccentricity(
    rng: &mut ChaCha8Rng,
    semi_major_axis_m: f64,
    pair_mass_kg: f64,
    component_radius_sum_m: f64,
    eccentricity_range: ValueRange,
    settings: &ResolvedGenerationConfig,
) -> Result<f64, GenerationError> {
    let period_days =
        std::f64::consts::TAU / kepler_mean_motion(semi_major_axis_m, pair_mass_kg) / 86_400.0;
    let period_blend = ((period_days / settings.stellar_orbits.circularization_period_days).ln()
        / (settings.stellar_orbits.full_eccentricity_period_days
            / settings.stellar_orbits.circularization_period_days)
            .ln())
    .clamp(0.0, 1.0);
    let period_cap = settings.stellar_orbits.short_period_eccentricity_max
        + period_blend
            * (eccentricity_range.max - settings.stellar_orbits.short_period_eccentricity_max)
                .max(0.0);
    let contact_cap = if component_radius_sum_m > 0.0 {
        1.0 - 1.2 * component_radius_sum_m / semi_major_axis_m
    } else {
        eccentricity_range.max
    };
    let maximum = eccentricity_range.max.min(period_cap).min(contact_cap);
    if !period_days.is_finite() || maximum < eccentricity_range.min {
        return Err(GenerationError::InvalidDerivedValue(
            "stellar eccentricity and periastron clearance",
        ));
    }
    Ok(sample_eccentricity_power_law(
        rng,
        ValueRange::new(eccentricity_range.min, maximum),
        settings.stellar_orbits.eccentricity_power,
    ))
}

fn mutual_inclination(first: OrbitElements, second: OrbitElements) -> f64 {
    let cosine = first.inclination_rad.cos() * second.inclination_rad.cos()
        + first.inclination_rad.sin()
            * second.inclination_rad.sin()
            * (first.longitude_ascending_node_rad - second.longitude_ascending_node_rad).cos();
    cosine.clamp(-1.0, 1.0).acos()
}

fn kepler_mean_motion(semi_major_axis_m: f64, total_mass_kg: f64) -> f64 {
    (GRAVITATIONAL_CONSTANT * total_mass_kg / semi_major_axis_m.powi(3)).sqrt()
}
