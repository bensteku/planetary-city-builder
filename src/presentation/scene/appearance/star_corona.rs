use super::super::geometry::STAR_STREAMER_FAN_COUNT;
use super::seed::{AppearanceRandom, mix_seed};
use super::star_profile::StarVisualProfile;
use bevy::prelude::{Vec3, Vec4};

pub(in crate::presentation) const STAR_CORONAL_HOLE_CAPACITY: usize = 2;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const STAR_CORONA_VISIBLE_STRENGTH_THRESHOLD: f32 = 0.05;

const CORONA_HOLE_SEED_SALT: u64 = 0x243f_6a88_85a3_08d3;
const STREAMER_FAN_SEED_SALT: u64 = 0x1319_8a2e_0370_7344;
const CORONA_EVENT_SALT: u64 = 0xa409_3822_299f_31d0;
const CORONA_EVENT_INDEX_SALT: u64 = 0x082e_fa98_ec4e_6c89;
const CORONA_MOTION_SALT: u64 = 0x4528_21e6_38d0_1377;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::presentation) struct CoronalHoleState {
    pub(in crate::presentation) center_direction: Vec3,
    pub(in crate::presentation) angular_radius_rad: f32,
    pub(in crate::presentation) strength: f32,
    pub(in crate::presentation) event_index: u64,
    pub(in crate::presentation) progress: f32,
    pub(in crate::presentation) duration_days: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::presentation) struct StreamerFanState {
    pub(in crate::presentation) root_direction: Vec3,
    pub(in crate::presentation) root_width_rad: f32,
    pub(in crate::presentation) orientation_rad: f32,
    /// Radial extension in dimensionless stellar radii.
    pub(in crate::presentation) length_radii: f32,
    /// Fan spread in dimensionless stellar radii.
    pub(in crate::presentation) spread_radii: f32,
    pub(in crate::presentation) strength: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) event_index: u64,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) progress: f32,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) duration_days: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::presentation) struct StarCoronaState {
    pub(in crate::presentation) holes: [CoronalHoleState; STAR_CORONAL_HOLE_CAPACITY],
    pub(in crate::presentation) streamer_fans: [StreamerFanState; STAR_STREAMER_FAN_COUNT],
    pub(in crate::presentation) motion: Vec4,
}

/// Returns deterministic large-scale corona features at sandbox time.
pub(in crate::presentation) fn star_corona_state(
    appearance_seed: u64,
    elapsed_days: f64,
    visual_profile: StarVisualProfile,
) -> StarCoronaState {
    let safe_elapsed_days = if elapsed_days.is_finite() {
        elapsed_days
    } else {
        0.0
    };
    let phase_seed = (mix_seed(appearance_seed ^ CORONA_MOTION_SALT) >> 40) as f64 / 16_777_215.0
        * std::f64::consts::TAU;
    let phase = |rate: f64| {
        (safe_elapsed_days * rate * f64::from(visual_profile.texture_rate) + phase_seed)
            .rem_euclid(std::f64::consts::TAU)
    };
    StarCoronaState {
        holes: std::array::from_fn(|index| {
            coronal_hole_state(appearance_seed, index, safe_elapsed_days, visual_profile)
        }),
        streamer_fans: std::array::from_fn(|index| {
            streamer_fan_state(appearance_seed, index, safe_elapsed_days, visual_profile)
        }),
        motion: Vec4::new(
            phase(0.018).sin() as f32,
            phase(0.018).cos() as f32,
            phase(0.0045).sin() as f32,
            phase(0.0014).cos() as f32,
        ),
    }
}

fn coronal_hole_state(
    appearance_seed: u64,
    index: usize,
    elapsed_days: f64,
    visual_profile: StarVisualProfile,
) -> CoronalHoleState {
    let slot_seed = mix_seed(
        appearance_seed
            ^ CORONA_HOLE_SEED_SALT
            ^ (index as u64).wrapping_mul(CORONA_EVENT_INDEX_SALT),
    );
    let mut schedule = AppearanceRandom(slot_seed);
    let period_days = f64::from(schedule.range_f32(170.0, 330.0));
    let phase_days = if index == 0 {
        period_days * 0.34
    } else {
        f64::from(schedule.range_f32(0.0, period_days as f32))
    };
    let occurrence_probability = if index == 0 {
        visual_profile.event_rate.clamp(0.55, 1.0)
    } else {
        (0.68 * visual_profile.event_rate).clamp(0.05, 0.95)
    };
    let (progress, event_index, duration_days, event_strength, mut event_random) = event_state(
        slot_seed,
        elapsed_days,
        period_days,
        phase_days,
        occurrence_probability,
        visual_profile.magnetic_activity,
    );

    let hemisphere = if event_random.range_f32(0.0, 1.0) < 0.5 {
        -1.0
    } else {
        1.0
    };
    let latitude_sine = hemisphere * event_random.range_f32(0.48, 0.92);
    let longitude = event_random.range_f32(0.0, std::f32::consts::TAU);
    let planar_radius = (1.0 - latitude_sine * latitude_sine).sqrt();
    let center_direction = Vec3::new(
        planar_radius * longitude.cos(),
        latitude_sine,
        planar_radius * longitude.sin(),
    );
    CoronalHoleState {
        center_direction,
        angular_radius_rad: event_random.range_f32(0.20, 0.42)
            * (0.86 + 0.14 * visual_profile.granulation_scale.sqrt()),
        strength: event_strength,
        event_index,
        progress,
        duration_days,
    }
}

fn streamer_fan_state(
    appearance_seed: u64,
    index: usize,
    elapsed_days: f64,
    visual_profile: StarVisualProfile,
) -> StreamerFanState {
    let slot_seed = mix_seed(
        appearance_seed
            ^ STREAMER_FAN_SEED_SALT
            ^ (index as u64).wrapping_mul(CORONA_EVENT_INDEX_SALT),
    );
    let mut schedule = AppearanceRandom(slot_seed);
    let period_days = f64::from(schedule.range_f32(105.0, 220.0));
    let phase_days = if index < 2 {
        period_days * 0.38
    } else {
        f64::from(schedule.range_f32(0.0, period_days as f32))
    };
    let occurrence_probability = if index < 2 {
        visual_profile.event_rate.clamp(0.55, 1.0)
    } else {
        (0.76 * visual_profile.event_rate).clamp(0.05, 0.95)
    };
    let (progress, event_index, duration_days, event_strength, mut event_random) = event_state(
        slot_seed,
        elapsed_days,
        period_days,
        phase_days,
        occurrence_probability,
        visual_profile.magnetic_activity,
    );

    let z = event_random.range_f32(-0.66, 0.66);
    let longitude = event_random.range_f32(0.0, std::f32::consts::TAU);
    let planar_radius = (1.0 - z * z).sqrt();
    let root_direction = Vec3::new(
        planar_radius * longitude.cos(),
        z,
        planar_radius * longitude.sin(),
    );
    let extent_scale = (0.78 + 0.28 * visual_profile.magnetic_activity.sqrt()).clamp(0.76, 1.36);
    StreamerFanState {
        root_direction,
        root_width_rad: event_random.range_f32(0.055, 0.13),
        orientation_rad: event_random.range_f32(0.0, std::f32::consts::TAU),
        length_radii: event_random.range_f32(0.48, 1.15) * extent_scale,
        spread_radii: event_random.range_f32(0.20, 0.62) * extent_scale,
        strength: event_strength * event_random.range_f32(0.36, 0.62),
        event_index,
        progress,
        duration_days,
    }
}

fn event_state(
    slot_seed: u64,
    elapsed_days: f64,
    period_days: f64,
    phase_days: f64,
    occurrence_probability: f32,
    activity_strength: f32,
) -> (f32, u64, f32, f32, AppearanceRandom) {
    let cycle_time = elapsed_days + phase_days;
    let event_index = (cycle_time / period_days).floor() as i64;
    let event_index_unsigned = event_index.max(0) as u64;
    let mut random = AppearanceRandom(mix_seed(
        slot_seed ^ CORONA_EVENT_SALT ^ event_index_unsigned.wrapping_mul(CORONA_EVENT_INDEX_SALT),
    ));
    let occurs = random.range_f32(0.0, 1.0) < occurrence_probability;
    let active_fraction = random.range_f32(0.66, 0.86);
    let active_start = random.range_f32(0.06, 0.14);
    let active_end = (active_start + active_fraction).min(0.96);
    let fade = (active_end - active_start) * random.range_f32(0.12, 0.20);
    let progress = (cycle_time / period_days).fract() as f32;
    let birth = smoothstep(active_start, active_start + fade, progress);
    let decay = 1.0 - smoothstep(active_end - fade, active_end, progress);
    let amplitude = random.range_f32(0.56, 1.0);
    let strength = if occurs {
        birth * decay * amplitude * activity_strength
    } else {
        0.0
    };
    let duration_days = (period_days * f64::from(active_end - active_start)) as f32;
    (
        progress,
        event_index_unsigned,
        duration_days,
        strength,
        random,
    )
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
