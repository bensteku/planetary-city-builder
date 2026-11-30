use bevy::math::{DQuat, DVec3};
use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::super::model::{BodyPath, OrbitElements, SpinState, ValueRange};
use super::GenerationError;
use super::physical::ensure_positive_finite;
use super::random::{GenerationStage, rng_for, sample_log_range};

const SPIN_TILT_SIGMA_RAD: f64 = 16.0_f64.to_radians();
const SPIN_TILT_ISOTROPIC_OUTLIER_PROBABILITY: f64 = 0.05;
pub(super) fn tidal_lock_spin(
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
pub(super) struct SpinStages {
    pub(super) period: GenerationStage,
    pub(super) pole: GenerationStage,
    pub(super) phase: GenerationStage,
}

pub(super) fn generate_spin(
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
