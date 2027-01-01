use std::collections::BTreeMap;
use std::mem::size_of;

use super::{GlobalSystemRecord, GlobalUniverseSettings};
use crate::universe::model::{
    BodyRecord, HabitabilityCell, MAX_MOONS_PER_PLANET, MAX_RING_GAPS, OrbitalFamilyScreen,
    OrbitalFrameRecord, PlanetHabitabilityAssessment, RingGap, SystemId,
};

/// Maximum estimated retained storage for the generated catalog's complete system records.
/// This excludes starfield storage, render assets, temporary generation buffers, and allocator
/// bookkeeping; the estimate still reserves room for worst-case configured family grids.
pub const MAX_GLOBAL_RETAINED_RECORD_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Maximum deterministic catalog work proxy. One unit represents a worst-case family, grid-cell,
/// phase-sample and stellar-source visit, plus one unit per possible retained body record.
pub const MAX_GLOBAL_GENERATION_WORK_UNITS: u64 = 17_000_000_000;

const ESTIMATED_CATALOG_MAP_NODE_OVERHEAD_BYTES: u64 = 64;
// Current SystemId and BodyId display strings fit within these reserved capacities.
const PROVISIONAL_SYSTEM_NAME_CAPACITY_BYTES: u128 = 32;
const PROVISIONAL_BODY_NAME_CAPACITY_BYTES: u128 = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GlobalCatalogResourceEstimate {
    /// Estimated retained record-vector capacities plus an estimate for catalog-map nodes.
    pub estimated_retained_record_bytes: u64,
    /// Worst-case screen phase/source visits plus possible body records for the requested count.
    pub deterministic_work_units: u64,
}

pub(super) fn estimate(
    settings: GlobalUniverseSettings,
) -> Result<GlobalCatalogResourceEstimate, crate::universe::GenerationConfigError> {
    let resolved = settings.system_generation.resolve()?;
    let system_count = u128::from(settings.system_count);
    let maximum_stars = u128::from(resolved.star_count.max);
    let maximum_frames = maximum_stars.saturating_sub(1);
    let maximum_family_grids = maximum_stars.saturating_mul(2).saturating_sub(1);
    let maximum_planets = u128::from(resolved.planet_count.max);
    let maximum_minor_moons = u128::from(resolved.minor_moons.count_per_planet.max);
    let maximum_bodies = maximum_stars.saturating_add(
        maximum_planets.saturating_mul(1 + u128::from(MAX_MOONS_PER_PLANET) + maximum_minor_moons),
    );
    let cells_per_side = u128::from(resolved.habitability_screen.cells_per_side);
    let cells_per_family = cells_per_side.saturating_mul(cells_per_side);
    let phase_samples = u128::from(resolved.habitability_screen.stellar_phase_samples);

    let per_system_bytes = type_bytes::<GlobalSystemRecord>()
        .saturating_add(maximum_frames.saturating_mul(type_bytes::<OrbitalFrameRecord>()))
        .saturating_add(maximum_bodies.saturating_mul(type_bytes::<BodyRecord>()))
        .saturating_add(PROVISIONAL_SYSTEM_NAME_CAPACITY_BYTES)
        .saturating_add(maximum_bodies.saturating_mul(PROVISIONAL_BODY_NAME_CAPACITY_BYTES))
        .saturating_add(
            maximum_family_grids
                .saturating_mul(type_bytes::<OrbitalFamilyScreen>())
                .saturating_add(
                    maximum_family_grids
                        .saturating_mul(cells_per_family)
                        .saturating_mul(type_bytes::<HabitabilityCell>()),
                ),
        )
        .saturating_add(
            maximum_planets.saturating_mul(type_bytes::<PlanetHabitabilityAssessment>()),
        )
        .saturating_add(
            maximum_bodies
                .saturating_mul(u128::from(MAX_RING_GAPS))
                .saturating_mul(type_bytes::<RingGap>()),
        )
        .saturating_add(u128::from(ESTIMATED_CATALOG_MAP_NODE_OVERHEAD_BYTES));
    let estimated_retained_record_bytes = system_count
        .saturating_mul(per_system_bytes)
        .saturating_add(type_bytes::<BTreeMap<SystemId, GlobalSystemRecord>>());

    let maximum_flux_source_visits = maximum_family_grids
        .saturating_mul(cells_per_family)
        .saturating_mul(phase_samples)
        .saturating_mul(maximum_stars);
    let deterministic_work_units =
        system_count.saturating_mul(maximum_flux_source_visits.saturating_add(maximum_bodies));

    Ok(GlobalCatalogResourceEstimate {
        estimated_retained_record_bytes: u64::try_from(estimated_retained_record_bytes)
            .unwrap_or(u64::MAX),
        deterministic_work_units: u64::try_from(deterministic_work_units).unwrap_or(u64::MAX),
    })
}

fn type_bytes<T>() -> u128 {
    size_of::<T>() as u128
}

#[cfg(test)]
mod tests;
