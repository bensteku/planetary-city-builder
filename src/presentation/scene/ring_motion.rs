use super::{appearance::RING_PHASE_SAMPLE_COUNT, geometry::smoothstep01};
use crate::universe::{GRAVITATIONAL_CONSTANT, RingSystemProfile};
use bevy::prelude::Vec4;

pub(super) fn evaluate_ring_phases(
    profile: &RingSystemProfile,
    host_mass_kg: f64,
    elapsed_seconds: f64,
) -> ([Vec4; RING_PHASE_SAMPLE_COUNT / 4], f32, f32, [f32; 3]) {
    let inner_radius_m = profile.inner_radius_m;
    let ring_width_m = profile.outer_radius_m - inner_radius_m;
    let mut phases = [0.0_f32; RING_PHASE_SAMPLE_COUNT];
    let mut mean_motions = [0.0_f64; RING_PHASE_SAMPLE_COUNT];

    for sample_index in 0..RING_PHASE_SAMPLE_COUNT {
        let radial_fraction = sample_index as f64 / (RING_PHASE_SAMPLE_COUNT - 1) as f64;
        let radius_m = inner_radius_m + ring_width_m * radial_fraction;
        let mean_motion = (GRAVITATIONAL_CONSTANT * host_mass_kg / radius_m.powi(3)).sqrt();
        mean_motions[sample_index] = mean_motion;
        phases[sample_index] =
            wrapped_ring_phase(profile.phase_at_epoch_rad, mean_motion, elapsed_seconds) as f32;
    }

    let mut maximum_phase_step = 0.0_f64;
    let mut maximum_phase_gradient = 0.0_f64;
    for pair in mean_motions.windows(2) {
        let phase_step = ((pair[1] - pair[0]) * elapsed_seconds).abs();
        maximum_phase_step = maximum_phase_step.max(phase_step);
        maximum_phase_gradient =
            maximum_phase_gradient.max(phase_step * (RING_PHASE_SAMPLE_COUNT - 1) as f64);
    }
    let phase_quality =
        (1.0 - smoothstep01(((maximum_phase_step as f32) - 2.2) / 0.9)).clamp(0.0, 1.0);
    let phase_gradient = if maximum_phase_gradient.is_finite() {
        maximum_phase_gradient.min(1.0e8) as f32
    } else {
        1.0e8
    };

    let phase_samples = std::array::from_fn(|pack_index| {
        let first = pack_index * 4;
        Vec4::new(
            phases[first],
            phases[first + 1],
            phases[first + 2],
            phases[first + 3],
        )
    });
    let phase_summary = [
        phases[0],
        phases[RING_PHASE_SAMPLE_COUNT / 2],
        phases[RING_PHASE_SAMPLE_COUNT - 1],
    ];
    (phase_samples, phase_gradient, phase_quality, phase_summary)
}

fn wrapped_ring_phase(
    phase_at_epoch_rad: f64,
    mean_motion_rad_s: f64,
    elapsed_seconds: f64,
) -> f64 {
    if mean_motion_rad_s <= 0.0 || !mean_motion_rad_s.is_finite() || !elapsed_seconds.is_finite() {
        return phase_at_epoch_rad.rem_euclid(std::f64::consts::TAU);
    }
    let cycle_seconds = std::f64::consts::TAU / mean_motion_rad_s;
    let time_in_cycle = elapsed_seconds.rem_euclid(cycle_seconds);
    (phase_at_epoch_rad + mean_motion_rad_s * time_in_cycle).rem_euclid(std::f64::consts::TAU)
}
