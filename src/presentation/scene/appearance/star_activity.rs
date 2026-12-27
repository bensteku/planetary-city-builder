use super::seed::{AppearanceRandom, mix_seed};
use super::star_profile::StarVisualProfile;
use bevy::prelude::Vec3;

const ACTIVITY_SEED_SALT: u64 = 0x6a09_e667_f3bc_c909;
const SITE_SEED_SALT: u64 = 0x9e37_79b9_7f4a_7c15;
const SITE_BOUNDARY_SALT: u64 = 0xd1b5_4a32_d192_ed03;
const EVENT_SEED_SALT: u64 = 0x94d0_49bb_1331_11eb;
const SITE_ACTIVITY_WINDOW_SALT: u64 = 0x4cf5_ad43_2745_937f;
const SITE_MEAN_PERIOD_MIN_DAYS: f32 = 20.0;
const SITE_MEAN_PERIOD_MAX_DAYS: f32 = 36.0;
const SITE_BOUNDARY_JITTER_DAYS: f64 = 3.0;
const ACTIVE_REGION_SCALE_MIN: f32 = 0.74;
const ACTIVE_REGION_SCALE_MAX: f32 = 2.0;

/// Seeded, renderer-facing description shared by the photosphere and atmosphere.
/// Values are presentation parameters, not authoritative stellar properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StarActivityComplex {
    pub(in crate::presentation) seed: u64,
    pub(in crate::presentation) center_direction: Vec3,
    pub(in crate::presentation) orientation_rad: f32,
    pub(in crate::presentation) footpoint_separation_rad: f32,
    pub(in crate::presentation) region_radius_rad: f32,
    pub(in crate::presentation) activity_strength: f32,
    pub(in crate::presentation) morphology_seed: u32,
    pub(in crate::presentation) site_cycle_mean_days: f64,
    pub(in crate::presentation) site_phase_days: f64,
    visual_profile: StarVisualProfile,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StarActivityState {
    pub(in crate::presentation) center_direction: Vec3,
    pub(in crate::presentation) orientation_rad: f32,
    pub(in crate::presentation) footpoint_separation_rad: f32,
    pub(in crate::presentation) region_radius_rad: f32,
    pub(in crate::presentation) morphology_seed: u32,
    pub(in crate::presentation) site_index: u64,
    pub(in crate::presentation) site_progress: f32,
    pub(in crate::presentation) site_duration_days: f32,
    pub(in crate::presentation) activity_strength: f32,
    pub(in crate::presentation) temporal_motion: Vec3,
    pub(in crate::presentation) eruption_scheduled: bool,
    pub(in crate::presentation) eruption_strength: f32,
    pub(in crate::presentation) eruption_progress: f32,
    pub(in crate::presentation) eruption_start_fraction: f32,
    pub(in crate::presentation) eruption_duration_fraction: f32,
    pub(in crate::presentation) eruption_amplitude: f32,
}

impl StarActivityComplex {
    pub(in crate::presentation) fn from_seed(seed: u64, visual_profile: StarVisualProfile) -> Self {
        let activity_seed = mix_seed(seed ^ ACTIVITY_SEED_SALT);
        let mut random = AppearanceRandom(activity_seed);
        let (center_direction, orientation_rad) = random_site_pose(&mut random);
        let activity_period_scale =
            f64::from(visual_profile.event_rate.sqrt().recip()).clamp(0.72, 1.75);
        let site_cycle_mean_days =
            f64::from(random.range_f32(SITE_MEAN_PERIOD_MIN_DAYS, SITE_MEAN_PERIOD_MAX_DAYS))
                * activity_period_scale;
        let region_scale = visual_profile
            .granulation_scale
            .sqrt()
            .clamp(ACTIVE_REGION_SCALE_MIN, ACTIVE_REGION_SCALE_MAX);
        Self {
            seed: activity_seed,
            center_direction,
            orientation_rad,
            footpoint_separation_rad: random.range_f32(0.035, 0.075) * region_scale,
            region_radius_rad: random.range_f32(0.055, 0.095) * region_scale,
            activity_strength: random.range_f32(0.72, 1.0) * visual_profile.magnetic_activity,
            morphology_seed: random.next_u64() as u32,
            site_cycle_mean_days,
            site_phase_days: site_cycle_mean_days * f64::from(random.range_f32(0.0, 1.0)),
            visual_profile,
        }
    }

    /// Returns a deterministic site and its lifecycle state at sandbox time.
    pub(in crate::presentation) fn state_at_days(self, elapsed_days: f64) -> StarActivityState {
        let cycle_time = elapsed_days + self.site_phase_days;
        let approximate_index = (cycle_time / self.site_cycle_mean_days).floor() as i64;
        let mut site_index = approximate_index;
        for candidate in (approximate_index - 1)..=(approximate_index + 1) {
            let start = site_boundary_days(self.seed, candidate, self.site_cycle_mean_days);
            let end = site_boundary_days(self.seed, candidate + 1, self.site_cycle_mean_days);
            if cycle_time >= start && cycle_time < end {
                site_index = candidate;
                break;
            }
        }
        let site_start = site_boundary_days(self.seed, site_index, self.site_cycle_mean_days);
        let site_end = site_boundary_days(self.seed, site_index + 1, self.site_cycle_mean_days);
        let site_duration_days = (site_end - site_start).max(1.0);
        let site_progress = ((cycle_time - site_start) / site_duration_days) as f32;
        let stable_site_index = site_index.max(0) as u64;
        let site_seed = mix_seed(self.seed ^ stable_site_index.wrapping_mul(SITE_SEED_SALT));
        let site = if site_index == 0 {
            ActivitySite {
                center_direction: self.center_direction,
                orientation_rad: self.orientation_rad,
                footpoint_separation_rad: self.footpoint_separation_rad,
                region_radius_rad: self.region_radius_rad,
                activity_strength: self.activity_strength,
                morphology_seed: self.morphology_seed,
                random_seed: site_seed,
            }
        } else {
            let mut random = AppearanceRandom(site_seed);
            let (center_direction, orientation_rad) = random_site_pose(&mut random);
            ActivitySite {
                center_direction,
                orientation_rad,
                footpoint_separation_rad: random.range_f32(0.035, 0.075)
                    * self
                        .visual_profile
                        .granulation_scale
                        .sqrt()
                        .clamp(ACTIVE_REGION_SCALE_MIN, ACTIVE_REGION_SCALE_MAX),
                region_radius_rad: random.range_f32(0.055, 0.095)
                    * self
                        .visual_profile
                        .granulation_scale
                        .sqrt()
                        .clamp(ACTIVE_REGION_SCALE_MIN, ACTIVE_REGION_SCALE_MAX),
                activity_strength: random.range_f32(0.72, 1.0)
                    * self.visual_profile.magnetic_activity,
                morphology_seed: random.next_u64() as u32,
                random_seed: random.next_u64(),
            }
        };

        let mut window_random =
            AppearanceRandom(mix_seed(site.random_seed ^ SITE_ACTIVITY_WINDOW_SALT));
        let active_duration = (window_random.range_f32(0.40, 0.60)
            * (0.82 + self.visual_profile.magnetic_activity * 0.18))
            .clamp(0.30, 0.68);
        let latest_start = (0.96 - active_duration).max(0.02);
        let active_start = window_random.range_f32(0.02, latest_start);
        let active_end = active_start + active_duration;
        let fade_width = active_duration * window_random.range_f32(0.10, 0.18);
        let birth = smoothstep(active_start, active_start + fade_width, site_progress);
        let decay = 1.0 - smoothstep(active_end - fade_width, active_end, site_progress);
        let activity_strength = site.activity_strength * birth * decay;
        let temporal_motion = Vec3::new(
            smooth_random_signal(
                site.random_seed,
                cycle_time,
                0.075 / f64::from(self.visual_profile.texture_rate),
                0x243f_6a88_85a3_08d3,
            ),
            smooth_random_signal(
                site.random_seed,
                cycle_time,
                0.9 / f64::from(self.visual_profile.texture_rate),
                0x1319_8a2e_0370_7344,
            ),
            smooth_random_signal(
                site.random_seed,
                cycle_time,
                5.5 / f64::from(self.visual_profile.texture_rate),
                0xa409_3822_299f_31d0,
            ),
        );
        let mut event_random = AppearanceRandom(mix_seed(site.random_seed ^ EVENT_SEED_SALT));
        let eruption_probability = (0.24 * self.visual_profile.event_rate).clamp(0.05, 0.55);
        let eruption_scheduled = event_random.range_f32(0.0, 1.0) < eruption_probability;
        let eruption_start_fraction = if eruption_scheduled {
            event_random.range_f32(0.18, 0.50)
        } else {
            0.0
        };
        let eruption_duration_fraction = if eruption_scheduled {
            event_random.range_f32(0.10, 0.32)
        } else {
            0.0
        };
        let eruption_amplitude = if eruption_scheduled {
            (event_random.range_f32(0.55, 1.0) * self.visual_profile.magnetic_activity.sqrt())
                .clamp(0.40, 1.35)
        } else {
            0.0
        };
        let eruption_progress = if eruption_scheduled {
            (site_progress - eruption_start_fraction) / eruption_duration_fraction
        } else {
            0.0
        };
        let (eruption_strength, eruption_progress) = if (0.0..1.0).contains(&eruption_progress) {
            let attack = smoothstep(0.0, 0.16, eruption_progress);
            let release = 1.0 - smoothstep(0.58, 1.0, eruption_progress);
            (
                attack * release * activity_strength * eruption_amplitude,
                eruption_progress,
            )
        } else {
            (0.0, 0.0)
        };

        StarActivityState {
            center_direction: site.center_direction,
            orientation_rad: site.orientation_rad,
            footpoint_separation_rad: site.footpoint_separation_rad,
            region_radius_rad: site.region_radius_rad,
            morphology_seed: site.morphology_seed,
            site_index: stable_site_index,
            site_progress,
            site_duration_days: site_duration_days as f32,
            activity_strength,
            temporal_motion,
            eruption_scheduled,
            eruption_strength,
            eruption_progress,
            eruption_start_fraction,
            eruption_duration_fraction,
            eruption_amplitude,
        }
    }
}

#[derive(Clone, Copy)]
struct ActivitySite {
    center_direction: Vec3,
    orientation_rad: f32,
    footpoint_separation_rad: f32,
    region_radius_rad: f32,
    activity_strength: f32,
    morphology_seed: u32,
    random_seed: u64,
}

fn random_site_pose(random: &mut AppearanceRandom) -> (Vec3, f32) {
    let z = random.range_f32(-0.72, 0.72);
    let longitude = random.range_f32(0.0, std::f32::consts::TAU);
    let planar_radius = (1.0 - z * z).sqrt();
    let direction = Vec3::new(
        planar_radius * longitude.cos(),
        z,
        planar_radius * longitude.sin(),
    );
    (direction, random.range_f32(0.0, std::f32::consts::TAU))
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn site_boundary_days(seed: u64, index: i64, mean_period_days: f64) -> f64 {
    let jitter =
        signed_hash(seed ^ SITE_BOUNDARY_SALT ^ (index as u64).wrapping_mul(SITE_SEED_SALT));
    index as f64 * mean_period_days + f64::from(jitter) * SITE_BOUNDARY_JITTER_DAYS
}

fn smooth_random_signal(seed: u64, elapsed_days: f64, knot_days: f64, salt: u64) -> f32 {
    if !elapsed_days.is_finite() {
        return 0.0;
    }
    let coordinate = elapsed_days / knot_days;
    let index = coordinate.floor() as i64;
    let fraction = (coordinate - index as f64) as f32;
    let blend = fraction * fraction * fraction * (fraction * (fraction * 6.0 - 15.0) + 10.0);
    let a = signed_hash(seed ^ salt ^ (index as u64).wrapping_mul(SITE_SEED_SALT));
    let b = signed_hash(seed ^ salt ^ ((index + 1) as u64).wrapping_mul(SITE_SEED_SALT));
    a + (b - a) * blend
}

fn signed_hash(value: u64) -> f32 {
    let bits = mix_seed(value) >> 40;
    (bits as f32 / 16_777_215.0) * 2.0 - 1.0
}
