use super::{appearance::RING_PHASE_SAMPLE_COUNT, geometry::smoothstep01};
use crate::universe::{
    DEFAULT_SANDBOX_TIME_SCALE, GRAVITATIONAL_CONSTANT, RingSystemProfile, SandboxClock,
};
use bevy::prelude::{Res, ResMut, Resource, Vec4};

pub(in crate::presentation) const RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND: f64 = 648.0;
pub(in crate::presentation) const RING_TIME_RATE_BLEND_END_MULTIPLIER: f64 = 10.0;

#[derive(Resource, Clone, Copy, Debug)]
pub(in crate::presentation) struct RingMotionClock {
    elapsed_seconds: f64,
    last_sandbox_elapsed_seconds: f64,
    last_nonzero_time_scale: f64,
}

impl Default for RingMotionClock {
    fn default() -> Self {
        Self {
            elapsed_seconds: 0.0,
            last_sandbox_elapsed_seconds: 0.0,
            last_nonzero_time_scale: DEFAULT_SANDBOX_TIME_SCALE,
        }
    }
}

impl RingMotionClock {
    pub(in crate::presentation) fn elapsed_seconds(self) -> f64 {
        self.elapsed_seconds
    }

    pub(in crate::presentation) fn synchronize_to_sandbox_clock(&mut self, clock: SandboxClock) {
        let sandbox_elapsed_seconds = clock.elapsed_seconds();
        let sandbox_delta = sandbox_elapsed_seconds - self.last_sandbox_elapsed_seconds;
        let mapping_scale = if clock.time_scale() > 0.0 {
            clock.time_scale()
        } else {
            self.last_nonzero_time_scale
        };

        self.apply_sandbox_delta(sandbox_delta, mapping_scale);
        self.last_sandbox_elapsed_seconds = sandbox_elapsed_seconds;
        self.remember_nonzero_time_scale(clock.time_scale());
    }

    pub(in crate::presentation) fn seek_to_sandbox_time(
        &mut self,
        sandbox_elapsed_seconds: f64,
        time_scale: f64,
    ) {
        let sandbox_delta = sandbox_elapsed_seconds - self.last_sandbox_elapsed_seconds;
        let mapping_scale = if time_scale > 0.0 {
            time_scale
        } else {
            self.last_nonzero_time_scale
        };

        self.apply_sandbox_delta(sandbox_delta, mapping_scale);
        self.last_sandbox_elapsed_seconds = sandbox_elapsed_seconds;
        self.remember_nonzero_time_scale(time_scale);
    }

    fn apply_sandbox_delta(&mut self, sandbox_delta: f64, time_scale: f64) {
        let presentation_delta = sandbox_delta * ring_presentation_time_multiplier(time_scale);
        let elapsed_seconds = self.elapsed_seconds + presentation_delta;
        if elapsed_seconds.is_finite() {
            self.elapsed_seconds = elapsed_seconds;
        }
    }

    fn remember_nonzero_time_scale(&mut self, time_scale: f64) {
        if time_scale.is_finite() && time_scale > 0.0 {
            self.last_nonzero_time_scale = time_scale;
        }
    }
}

pub(in crate::presentation) fn ring_effective_time_rate(time_scale: f64) -> f64 {
    if !time_scale.is_finite() || time_scale <= 0.0 {
        return 0.0;
    }

    let cap = RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND;
    let blend_end = cap * RING_TIME_RATE_BLEND_END_MULTIPLIER;
    if time_scale <= cap {
        return time_scale;
    }
    if time_scale >= blend_end {
        return cap;
    }

    let blend_position = (time_scale - cap) / (blend_end - cap);
    let blend_weight = blend_position * blend_position * (3.0 - 2.0 * blend_position);
    time_scale + (cap - time_scale) * blend_weight
}

pub(in crate::presentation) fn ring_presentation_time_multiplier(time_scale: f64) -> f64 {
    if !time_scale.is_finite() || time_scale <= 0.0 {
        0.0
    } else {
        (ring_effective_time_rate(time_scale) / time_scale).clamp(0.0, 1.0)
    }
}

pub(super) fn synchronize_ring_motion_clock(
    clock: Res<SandboxClock>,
    mut ring_motion_clock: ResMut<RingMotionClock>,
) {
    ring_motion_clock.synchronize_to_sandbox_clock(*clock);
}

pub(super) struct RingPhaseField {
    pub phase_offsets: [Vec4; RING_PHASE_SAMPLE_COUNT / 4],
    pub differential_phase_span_rad: f32,
    pub phase_table_quality: f32,
    pub reference_phase_rad: f32,
    pub phase_summary_rad: [f32; 3],
}

pub(super) fn evaluate_ring_phases(
    profile: &RingSystemProfile,
    host_mass_kg: f64,
    elapsed_seconds: f64,
) -> RingPhaseField {
    let inner_radius_m = profile.inner_radius_m;
    let ring_width_m = profile.outer_radius_m - inner_radius_m;
    let mut phase_offsets = [0.0_f64; RING_PHASE_SAMPLE_COUNT];
    let mut mean_motions = [0.0_f64; RING_PHASE_SAMPLE_COUNT];

    for sample_index in 0..RING_PHASE_SAMPLE_COUNT {
        let radial_fraction = sample_index as f64 / (RING_PHASE_SAMPLE_COUNT - 1) as f64;
        let radius_m = inner_radius_m + ring_width_m * radial_fraction;
        let mean_motion = (GRAVITATIONAL_CONSTANT * host_mass_kg / radius_m.powi(3)).sqrt();
        mean_motions[sample_index] = mean_motion;
        let differential_mean_motion = mean_motion - profile.reference_mean_motion_rad_s;
        phase_offsets[sample_index] = differential_mean_motion * elapsed_seconds;
    }

    let mut maximum_phase_step = 0.0_f64;
    let mut maximum_phase_gradient = 0.0_f64;
    for pair in phase_offsets.windows(2) {
        let phase_step = (pair[1] - pair[0]).abs();
        maximum_phase_step = maximum_phase_step.max(phase_step);
        maximum_phase_gradient =
            maximum_phase_gradient.max(phase_step * (RING_PHASE_SAMPLE_COUNT - 1) as f64);
    }
    let phase_quality = if maximum_phase_step.is_finite() {
        (1.0 - smoothstep01(((maximum_phase_step as f32) - 2.2) / 0.9)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let phase_gradient = if maximum_phase_gradient.is_finite() {
        maximum_phase_gradient.min(1.0e8) as f32
    } else {
        1.0e8
    };

    let packed_offsets = std::array::from_fn(|pack_index| {
        let first = pack_index * 4;
        let offset = |index: usize| {
            if phase_quality > 0.0 && phase_offsets[index].is_finite() {
                phase_offsets[index] as f32
            } else {
                0.0
            }
        };
        Vec4::new(
            offset(first),
            offset(first + 1),
            offset(first + 2),
            offset(first + 3),
        )
    });
    let phase_summary_rad = [
        wrapped_ring_phase(profile.phase_at_epoch_rad, mean_motions[0], elapsed_seconds) as f32,
        wrapped_ring_phase(
            profile.phase_at_epoch_rad,
            profile.reference_mean_motion_rad_s,
            elapsed_seconds,
        ) as f32,
        wrapped_ring_phase(
            profile.phase_at_epoch_rad,
            mean_motions[RING_PHASE_SAMPLE_COUNT - 1],
            elapsed_seconds,
        ) as f32,
    ];
    let reference_phase_rad = wrapped_ring_phase(
        profile.phase_at_epoch_rad,
        profile.reference_mean_motion_rad_s,
        elapsed_seconds,
    ) as f32;
    RingPhaseField {
        phase_offsets: packed_offsets,
        differential_phase_span_rad: phase_gradient,
        phase_table_quality: phase_quality,
        reference_phase_rad,
        phase_summary_rad,
    }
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
