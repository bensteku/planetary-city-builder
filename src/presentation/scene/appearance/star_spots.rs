use super::star_activity::StarActivityComplex;
use super::{seed::mix_seed, star::StarPresentationInput, star_activity::StarActivityState};

const SPOT_SITE_SEED_SALT: u64 = 0x3c6e_f372_fe94_f82b;
const SPOT_SITE_INDEX_SALT: u64 = 0xbb67_ae85_84ca_a73b;
const SUNSPOT_PRESENCE_SALT: u64 = 0x510e_527f_ade6_82d1;
pub(in crate::presentation) const STAR_SPOT_SITE_TIME_MULTIPLIER: f64 = 1.0;

pub(in crate::presentation) const STAR_SPOT_GROUP_COUNT: usize = 8;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const STAR_SITE_VISIBLE_STRENGTH_THRESHOLD: f32 = 0.08;

/// Returns deterministic magnetic active-region tracks whose strengths fade as sites are replaced.
/// The first track shares the primary activity site that anchors the loop arcade.
pub(in crate::presentation) fn star_spot_states(
    input: StarPresentationInput,
    elapsed_days: f64,
) -> [StarActivityState; STAR_SPOT_GROUP_COUNT] {
    std::array::from_fn(|index| {
        if index == 0 {
            input.activity.state_at_days(elapsed_days)
        } else {
            let site_seed = mix_seed(
                input.appearance_seed
                    ^ SPOT_SITE_SEED_SALT
                    ^ (index as u64).wrapping_mul(SPOT_SITE_INDEX_SALT),
            );
            StarActivityComplex::from_seed(site_seed, input.visual_profile)
                .state_at_days(elapsed_days * STAR_SPOT_SITE_TIME_MULTIPLIER)
        }
    })
}

/// Gives only some otherwise active magnetic regions a visible sunspot group.
/// The weight is stable for one seeded region and changes when that region is replaced.
pub(in crate::presentation) fn sunspot_region_weight(state: StarActivityState) -> f32 {
    let value = (mix_seed(u64::from(state.morphology_seed) ^ SUNSPOT_PRESENCE_SALT) >> 40) as f32
        * (1.0 / 16_777_215.0);
    let blend = ((value - 0.52) / (0.64 - 0.52)).clamp(0.0, 1.0);
    blend * blend * (3.0 - 2.0 * blend)
}

/// Counts sites with visible seeded activity at the current simulation time.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) fn active_star_site_count(
    sites: &[StarActivityState; STAR_SPOT_GROUP_COUNT],
) -> usize {
    sites
        .iter()
        .filter(|site| site.activity_strength >= STAR_SITE_VISIBLE_STRENGTH_THRESHOLD)
        .count()
}
