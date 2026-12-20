use super::star_activity::StarActivityComplex;
use super::{seed::mix_seed, star::StarPresentationInput, star_activity::StarActivityState};

const SPOT_SITE_SEED_SALT: u64 = 0x3c6e_f372_fe94_f82b;
const SPOT_SITE_INDEX_SALT: u64 = 0xbb67_ae85_84ca_a73b;
pub(in crate::presentation) const STAR_SPOT_SITE_TIME_MULTIPLIER: f64 = 1.0;

pub(in crate::presentation) const STAR_SPOT_GROUP_COUNT: usize = 8;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const STAR_SITE_VISIBLE_STRENGTH_THRESHOLD: f32 = 0.08;

/// Returns deterministic spot/plage sites whose strengths fade as each site is replaced.
/// The first group shares the primary activity site that anchors the loop arcade.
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
            StarActivityComplex::from_seed(site_seed)
                .state_at_days(elapsed_days * STAR_SPOT_SITE_TIME_MULTIPLIER)
        }
    })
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
