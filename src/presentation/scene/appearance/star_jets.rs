use super::super::geometry::STAR_JET_COUNT;
use super::seed::{AppearanceRandom, mix_seed};
use super::star_profile::StarVisualProfile;

const JET_SLOT_SEED_SALT: u64 = 0x510e_527f_ade6_82d1;
const JET_EVENT_SEED_SALT: u64 = 0x9b05_688c_2b3e_6c1f;
const JET_EVENT_INDEX_SALT: u64 = 0x1f83_d9ab_fb41_bd6b;
const JET_MEAN_PERIOD_SECONDS: (f32, f32) = (300.0, 510.0);
const JET_EVENT_DURATION_SECONDS: (f32, f32) = (48.0, 112.0);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::presentation) struct StarJetState {
    pub(in crate::presentation) scheduled: bool,
    pub(in crate::presentation) event_index: u64,
    pub(in crate::presentation) progress: f32,
    pub(in crate::presentation) strength: f32,
    pub(in crate::presentation) duration_seconds: f32,
    pub(in crate::presentation) length_scale: f32,
    pub(in crate::presentation) orientation_rad: f32,
}

/// Evaluates seeded, jittered jet events directly from sandbox time.
pub(in crate::presentation) fn star_jet_states(
    appearance_seed: u64,
    elapsed_seconds: f64,
    visual_profile: StarVisualProfile,
) -> [StarJetState; STAR_JET_COUNT] {
    let time = if elapsed_seconds.is_finite() {
        elapsed_seconds.max(0.0)
    } else {
        0.0
    };
    std::array::from_fn(|index| {
        let slot_seed = mix_seed(
            appearance_seed
                ^ JET_SLOT_SEED_SALT
                ^ (index as u64).wrapping_mul(JET_EVENT_INDEX_SALT),
        );
        state_at_time(slot_seed, index, time, visual_profile)
    })
}

fn state_at_time(
    seed: u64,
    slot: usize,
    time: f64,
    visual_profile: StarVisualProfile,
) -> StarJetState {
    let mut slot_random = AppearanceRandom(seed);
    let rate_scale = f64::from(visual_profile.event_rate.sqrt());
    let mean_period =
        f64::from(slot_random.range_f32(JET_MEAN_PERIOD_SECONDS.0, JET_MEAN_PERIOD_SECONDS.1))
            / rate_scale;
    let phase_offset = if slot == 0 {
        0.0
    } else {
        f64::from(slot_random.range_f32(0.0, mean_period as f32))
    };
    let approximate_index = ((time - phase_offset) / mean_period).floor() as i64;

    for candidate in (approximate_index - 1)..=(approximate_index + 1) {
        let event_seed = mix_seed(
            seed ^ JET_EVENT_SEED_SALT ^ (candidate as u64).wrapping_mul(JET_EVENT_INDEX_SALT),
        );
        let mut event_random = AppearanceRandom(event_seed);
        let is_initial_jet = slot == 0 && candidate == 0;
        let timing_jitter = if is_initial_jet {
            0.0
        } else {
            f64::from(
                event_random.range_f32(-(mean_period as f32) * 0.10, mean_period as f32 * 0.10),
            )
        };
        let start = phase_offset + candidate as f64 * mean_period + timing_jitter;
        let occurrence_probability = (0.72 * visual_profile.event_rate).clamp(0.08, 0.95);
        let occurrence = (is_initial_jet && visual_profile.magnetic_activity >= 0.55)
            || event_random.range_f32(0.0, 1.0) < occurrence_probability;
        let duration = event_random
            .range_f32(JET_EVENT_DURATION_SECONDS.0, JET_EVENT_DURATION_SECONDS.1)
            / rate_scale as f32;
        let activity_scale = visual_profile.magnetic_activity.sqrt();
        let amplitude = event_random.range_f32(0.62, 1.0) * activity_scale;
        let length_scale = event_random.range_f32(0.72, 1.34) * activity_scale.clamp(0.72, 1.30);
        let orientation_rad = event_random.range_f32(0.0, std::f32::consts::TAU);
        let progress = ((time - start) / f64::from(duration)) as f32;
        if occurrence && (0.0..1.0).contains(&progress) {
            let attack = smoothstep(0.0, 0.14, progress);
            let decay = 1.0 - smoothstep(0.68, 1.0, progress);
            return StarJetState {
                scheduled: true,
                event_index: candidate.max(0) as u64,
                progress,
                strength: amplitude * attack * decay,
                duration_seconds: duration,
                length_scale,
                orientation_rad,
            };
        }
    }

    StarJetState::default()
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
