use std::collections::{BTreeSet, HashSet};

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::universe::model::{BodyId, BodyPath, BodyRecord, NameDrawPolicy, SystemId};

use super::{NameConditionError, NameListCatalog, NameTarget};

/// Naming algorithm version. The owner orders version changes; behavior may evolve under v1.
const NAMING_ALGORITHM_VERSION: u64 = 1;
/// Stable domain tag separating name draws from physical generation streams.
const NAME_SEED_DOMAIN: u64 = 0x4d32_4e41_4d45_0000;

/// Assign names to a newly generated system and its bodies, preserving ID placeholders when no
/// eligible candidate remains. Each target has an independent naming stream, separate from the
/// physical generation streams.
pub(crate) fn assign_generated_names(
    system_id: SystemId,
    system_seed: u64,
    system_name: &mut String,
    bodies: &mut [BodyRecord],
    catalog: &NameListCatalog,
    policy: NameDrawPolicy,
) -> Result<(), NameConditionError> {
    let mut used_names = HashSet::new();
    let mut used_entry_ids = BTreeSet::new();
    if policy == NameDrawPolicy::Unique {
        used_names.insert(system_name.clone());
        used_names.extend(bodies.iter().map(|body| body.name.clone()));
    }

    let mut system_rng = naming_rng(system_seed, system_id, 0);
    let system_placeholder = system_name.clone();
    if policy == NameDrawPolicy::Unique {
        used_names.remove(&system_placeholder);
    }
    if let Some(selection) = choose_name(
        catalog,
        &NameTarget::system(),
        policy,
        &used_names,
        &used_entry_ids,
        &mut system_rng,
    )? {
        *system_name = selection.name.to_owned();
        if policy == NameDrawPolicy::Unique {
            used_names.insert(selection.name.to_owned());
        }
        if let Some(entry_id) = selection.qualified_entry_id {
            used_entry_ids.insert(entry_id);
        }
    } else if policy == NameDrawPolicy::Unique {
        used_names.insert(system_placeholder);
    }

    for body in bodies {
        let mut rng = naming_rng(system_seed, system_id, body_key(body.id));
        let body_placeholder = body.name.clone();
        if policy == NameDrawPolicy::Unique {
            used_names.remove(&body_placeholder);
        }
        if let Some(selection) = choose_name(
            catalog,
            &NameTarget::from_body(body),
            policy,
            &used_names,
            &used_entry_ids,
            &mut rng,
        )? {
            body.name = selection.name.to_owned();
            if policy == NameDrawPolicy::Unique {
                used_names.insert(selection.name.to_owned());
            }
            if let Some(entry_id) = selection.qualified_entry_id {
                used_entry_ids.insert(entry_id);
            }
        } else if policy == NameDrawPolicy::Unique {
            used_names.insert(body_placeholder);
        }
    }
    Ok(())
}

pub(super) fn choose_name<'a>(
    catalog: &'a NameListCatalog,
    target: &NameTarget,
    policy: NameDrawPolicy,
    used_names: &HashSet<String>,
    used_entry_ids: &BTreeSet<String>,
    rng: &mut ChaCha8Rng,
) -> Result<Option<NameSelection<'a>>, NameConditionError> {
    let eligible = catalog.eligible_lists_with_used_entry_ids(target, used_entry_ids)?;
    let candidate_lists: Vec<_> = eligible
        .iter()
        .filter(|list| {
            policy == NameDrawPolicy::AllowRedraws
                || list
                    .entries
                    .iter()
                    .any(|entry| !used_names.contains(entry.name))
        })
        .collect();
    if candidate_lists.is_empty() {
        return Ok(None);
    }

    let list_index = weighted_index(&candidate_lists, |list| list.weight, rng);
    let list = candidate_lists[list_index];
    let candidate_entries: Vec<_> = list
        .entries
        .iter()
        .filter(|entry| policy == NameDrawPolicy::AllowRedraws || !used_names.contains(entry.name))
        .collect();
    let entry_index = weighted_index(&candidate_entries, |entry| entry.weight, rng);
    let entry = candidate_entries[entry_index];
    let qualified_entry_id = entry.id.map(|entry_id| format!("{}/{}", list.id, entry_id));
    Ok(Some(NameSelection {
        name: entry.name,
        qualified_entry_id,
    }))
}

pub(super) struct NameSelection<'a> {
    pub name: &'a str,
    pub qualified_entry_id: Option<String>,
}

pub(super) fn weighted_index<T>(
    items: &[T],
    weight: impl Fn(&T) -> f64,
    rng: &mut ChaCha8Rng,
) -> usize {
    let maximum = items.iter().map(&weight).fold(0.0_f64, f64::max);
    let total = items.iter().map(|item| weight(item) / maximum).sum::<f64>();
    let mut draw = rng.random::<f64>() * total;
    for (index, item) in items.iter().enumerate() {
        draw -= weight(item) / maximum;
        if draw < 0.0 {
            return index;
        }
    }
    items.len() - 1
}

pub(super) fn naming_rng(system_seed: u64, system_id: SystemId, target_key: u64) -> ChaCha8Rng {
    let seed = mix64(
        system_seed
            ^ NAME_SEED_DOMAIN
            ^ NAMING_ALGORITHM_VERSION
            ^ system_id.0.rotate_left(17)
            ^ target_key.rotate_left(39),
    );
    ChaCha8Rng::seed_from_u64(seed)
}

fn body_key(id: BodyId) -> u64 {
    match id.path {
        BodyPath::Star => 1_u64 << 56,
        BodyPath::StarCompanion { index } => (2_u64 << 56) | u64::from(index),
        BodyPath::Planet { index } => (3_u64 << 56) | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => (4_u64 << 56) | (u64::from(planet_index) << 16) | u64::from(moon_index),
        BodyPath::MinorMoon {
            planet_index,
            minor_index,
        } => (5_u64 << 56) | (u64::from(planet_index) << 16) | u64::from(minor_index),
    }
}

fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}
