use super::seed::{AppearanceRandom, mix_seed};
use crate::universe::{SOLAR_MASS_KG, SOLAR_RADIUS_M};

pub(in crate::presentation) const STAR_VISUAL_PROFILE_VERSION: u32 = 2;
const STAR_PROFILE_SEED_SALT: u64 = 0x3c6e_f372_fe94_f82b;
const SOLAR_EFFECTIVE_TEMPERATURE_K: f64 = 5_772.0;
const SOLAR_ROTATION_PERIOD_DAYS: f64 = 25.0;
const SECONDS_PER_DAY: f64 = 86_400.0;
const GRANULATION_SCALE_MIN: f64 = 0.45;
const GRANULATION_SCALE_LINEAR_MAX: f64 = 1.70;
const GRANULATION_SCALE_LOG_GAIN: f64 = 0.28;
const GRANULATION_SCALE_OUTPUT_MIN: f32 = 0.40;
const GRANULATION_SCALE_OUTPUT_MAX: f32 = 3.0;

/// Deterministic, renderer-facing variation derived from physical star inputs.
///
/// Values are presentation multipliers. They are intentionally approximate and do not
/// change authoritative luminosity, spin, or other physical state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StarVisualProfile {
    pub(in crate::presentation) version: u32,
    pub(in crate::presentation) rotation_period_days: f64,
    pub(in crate::presentation) convective_activity: f32,
    pub(in crate::presentation) magnetic_activity: f32,
    pub(in crate::presentation) granulation_scale: f32,
    pub(in crate::presentation) granulation_contrast: f32,
    pub(in crate::presentation) spot_coverage_multiplier: f32,
    pub(in crate::presentation) event_rate: f32,
    pub(in crate::presentation) texture_rate: f32,
}

impl StarVisualProfile {
    pub(in crate::presentation) fn from_star(
        appearance_seed: u64,
        mass_kg: f64,
        radius_m: f64,
        effective_temperature_k: f64,
        angular_speed_rad_s: f64,
    ) -> Self {
        let mass_solar = (mass_kg / SOLAR_MASS_KG).clamp(1.0e-6, 1.0e6);
        let radius_solar = (radius_m / SOLAR_RADIUS_M).clamp(1.0e-6, 1.0e6);
        let rotation_period_days = rotation_period_days(angular_speed_rad_s);
        let convective_activity = convective_activity_weight(effective_temperature_k);

        // Rotation provides a bounded activity trend. The square-root response avoids
        // turning the broad generated spin ranges into extreme feature counts.
        let rotation_response = (SOLAR_ROTATION_PERIOD_DAYS / rotation_period_days)
            .sqrt()
            .clamp(0.55, 1.65) as f32;
        let mut random = AppearanceRandom(mix_seed(appearance_seed ^ STAR_PROFILE_SEED_SALT));
        let activity_scatter = random.range_f32(0.82, 1.18);
        let granulation_scatter = random.range_f32(0.92, 1.08);
        let spot_scatter = random.range_f32(0.82, 1.22);
        let event_scatter = random.range_f32(0.85, 1.15);

        let magnetic_activity =
            (convective_activity * rotation_response * activity_scatter).clamp(0.06, 1.75);

        // This dimensionless pressure-scale-height proxy maps (T_eff * R / M) relative
        // to solar values. It controls visible cell size, not the star's physical radius.
        let granulation_ratio =
            (effective_temperature_k / SOLAR_EFFECTIVE_TEMPERATURE_K) * (radius_solar / mass_solar);
        let granulation_scale = if granulation_ratio <= GRANULATION_SCALE_LINEAR_MAX {
            granulation_ratio.max(GRANULATION_SCALE_MIN)
        } else {
            GRANULATION_SCALE_LINEAR_MAX
                + GRANULATION_SCALE_LOG_GAIN
                    * (granulation_ratio / GRANULATION_SCALE_LINEAR_MAX).ln()
        } as f32
            * granulation_scatter;
        let granulation_scale =
            granulation_scale.clamp(GRANULATION_SCALE_OUTPUT_MIN, GRANULATION_SCALE_OUTPUT_MAX);

        let granulation_contrast =
            (0.86 + 0.14 * magnetic_activity).clamp(0.82, 1.12) * random.range_f32(0.92, 1.08);
        let spot_coverage_multiplier = spot_scatter.clamp(0.75, 1.25);
        let event_rate = (magnetic_activity.sqrt() * event_scatter).clamp(0.22, 1.80);
        let texture_rate = magnetic_activity.sqrt().clamp(0.65, 1.35);

        Self {
            version: STAR_VISUAL_PROFILE_VERSION,
            rotation_period_days,
            convective_activity,
            magnetic_activity,
            granulation_scale,
            granulation_contrast,
            spot_coverage_multiplier,
            event_rate,
            texture_rate,
        }
    }
}

fn rotation_period_days(angular_speed_rad_s: f64) -> f64 {
    let rate = angular_speed_rad_s.abs();
    if !rate.is_finite() || rate <= f64::MIN_POSITIVE {
        return 180.0;
    }
    let period_days = std::f64::consts::TAU / rate / SECONDS_PER_DAY;
    if period_days.is_finite() {
        period_days.clamp(0.1, 1.0e6)
    } else {
        1.0e6
    }
}

fn convective_activity_weight(effective_temperature_k: f64) -> f32 {
    // Dwarf stars cool enough for substantial outer convection retain the solar recipe.
    // The fade suppresses solar-type magnetic structures for hotter, radiative-envelope stars.
    let normalized =
        ((effective_temperature_k - 6_200.0) / (8_500.0 - 6_200.0)).clamp(0.0, 1.0) as f32;
    let fade = normalized * normalized * (3.0 - 2.0 * normalized);
    1.0 - 0.88 * fade
}
