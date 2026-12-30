use std::collections::BTreeSet;
use std::fmt;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::starfield::{
    StarfieldOffsetM, StarfieldOriginPlacement, StarfieldPositionM, StarfieldRotation,
    StarfieldSettingsError, generate_starfield_at_origin,
};

use super::super::{GenerationError, generate_system};
use super::{
    GLOBAL_UNIVERSE_GENERATOR_VERSION, GlobalSystemRecord, GlobalUniverse, GlobalUniverseError,
    GlobalUniverseSettings, PlayableRegionPlacement, SystemLocalization,
};
use crate::universe::SystemId;

const SYSTEM_ID_DOMAIN: u64 = 0x4d32_5359_535f_4944;
const SYSTEM_CONTENT_DOMAIN: u64 = 0x4d32_5359_535f_434f;
const SYSTEM_PLACEMENT_DOMAIN: u64 = 0x4d32_5359_535f_504c;
const PLAYABLE_REGION_PLACEMENT_DOMAIN: u64 = 0x4d32_504c_4159_4552;
const STARFIELD_DATA_DOMAIN: u64 = 0x4d32_5354_4152_4644;

/// Build global placement, starfield data, and the complete generated system catalog.
pub fn generate_global_universe(
    world_seed: u64,
    settings: GlobalUniverseSettings,
) -> Result<GlobalUniverse, GlobalUniverseGenerationError> {
    settings
        .validate()
        .map_err(GlobalUniverseGenerationError::InvalidSettings)?;

    let systems = generate_global_system_catalog(world_seed, settings)
        .map_err(GlobalUniverseGenerationError::CatalogGeneration)?;
    let playable_region_placement = sample_playable_region_placement(world_seed, settings)?;
    // Earth/Sol is a virtual interstellar anchor. It is represented only by starfield fixtures,
    // never by a catalog system or a destination in the interstellar view.
    let starfield_origin = StarfieldOriginPlacement {
        sol_to_origin_m: playable_region_placement.earth_to_center_m(),
    };
    let starfield_seed = derive_seed(world_seed, STARFIELD_DATA_DOMAIN, 0);
    let starfield = generate_starfield_at_origin(
        starfield_seed,
        settings.starfield_generation(),
        starfield_origin,
    )
    .map_err(GlobalUniverseGenerationError::StarfieldGeneration)?;
    GlobalUniverse::new(
        world_seed,
        settings,
        systems,
        starfield,
        playable_region_placement,
    )
    .map_err(GlobalUniverseGenerationError::UniverseConstruction)
}

/// Build all configured systems in catalog-index order. Each index has independent ID,
/// content, and placement streams, so processing order cannot shift another system's output.
pub fn generate_global_system_catalog(
    world_seed: u64,
    settings: GlobalUniverseSettings,
) -> Result<Vec<GlobalSystemRecord>, GlobalCatalogGenerationError> {
    settings
        .validate()
        .map_err(GlobalCatalogGenerationError::InvalidSettings)?;

    let system_count = settings.system_count();
    let mut records = Vec::new();
    records
        .try_reserve_exact(system_count as usize)
        .map_err(|_| GlobalCatalogGenerationError::CatalogAllocationFailed(system_count))?;
    let mut ids = BTreeSet::new();

    for catalog_index in 0..system_count {
        let record = generate_record_for_index(world_seed, catalog_index, settings)?;
        if !ids.insert(record.id()) {
            return Err(GlobalCatalogGenerationError::DuplicateGeneratedSystemId {
                catalog_index,
                system_id: record.id(),
            });
        }
        records.push(record);
    }

    Ok(records)
}

/// Generate one catalog slot independently of the order in which other slots are requested.
pub fn generate_global_system_record(
    world_seed: u64,
    catalog_index: u32,
    settings: GlobalUniverseSettings,
) -> Result<GlobalSystemRecord, GlobalCatalogGenerationError> {
    settings
        .validate()
        .map_err(GlobalCatalogGenerationError::InvalidSettings)?;
    if catalog_index >= settings.system_count() {
        return Err(GlobalCatalogGenerationError::CatalogIndexOutOfRange {
            index: catalog_index,
            count: settings.system_count(),
        });
    }

    generate_record_for_index(world_seed, catalog_index, settings)
}

fn generate_record_for_index(
    world_seed: u64,
    catalog_index: u32,
    settings: GlobalUniverseSettings,
) -> Result<GlobalSystemRecord, GlobalCatalogGenerationError> {
    let id = system_id_for_index(world_seed, catalog_index);
    let system_seed = derive_seed(world_seed, SYSTEM_CONTENT_DOMAIN, id.0);
    let system =
        generate_system(id, system_seed, settings.system_generation()).map_err(|error| {
            GlobalCatalogGenerationError::SystemGeneration {
                catalog_index,
                system_id: id,
                error,
            }
        })?;

    let mut placement_rng =
        ChaCha8Rng::seed_from_u64(derive_seed(world_seed, SYSTEM_PLACEMENT_DOMAIN, id.0));
    let bounds = settings.starfield_generation().bounds;
    let position_m = sample_position_in_sphere(bounds.playable_radius_m, &mut placement_rng);
    let system_to_starfield_rotation = sample_uniform_rotation(&mut placement_rng);
    let localization =
        SystemLocalization::new(position_m, system_to_starfield_rotation).map_err(|error| {
            GlobalCatalogGenerationError::InvalidGeneratedLocalization {
                catalog_index,
                system_id: id,
                error,
            }
        })?;

    GlobalSystemRecord::new(system, localization).map_err(|error| {
        GlobalCatalogGenerationError::InvalidGeneratedRecord {
            catalog_index,
            system_id: id,
            error,
        }
    })
}

fn system_id_for_index(world_seed: u64, catalog_index: u32) -> SystemId {
    let id = derive_seed(world_seed, SYSTEM_ID_DOMAIN, u64::from(catalog_index));
    SystemId(id.max(1))
}

fn derive_seed(world_seed: u64, domain: u64, stable_identity: u64) -> u64 {
    mix64(
        mix64(world_seed ^ 0x4d32_474c_4f42_414c ^ u64::from(GLOBAL_UNIVERSE_GENERATOR_VERSION))
            ^ mix64(domain)
            ^ mix64(stable_identity),
    )
}

fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn sample_position_in_sphere(radius_m: f64, rng: &mut ChaCha8Rng) -> StarfieldPositionM {
    let z = rng.random_range(-1.0_f64..1.0);
    let azimuth_rad = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let planar_scale = (1.0 - z * z).sqrt();
    let radial_distance_m = radius_m * rng.random_range(0.0_f64..1.0).cbrt();
    StarfieldPositionM::new(
        radial_distance_m * planar_scale * azimuth_rad.cos(),
        radial_distance_m * planar_scale * azimuth_rad.sin(),
        radial_distance_m * z,
    )
}

fn sample_uniform_rotation(rng: &mut ChaCha8Rng) -> StarfieldRotation {
    let first = rng.random_range(0.0_f64..1.0);
    let second_angle = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let third_angle = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let first_radius = (1.0 - first).sqrt();
    let second_radius = first.sqrt();

    StarfieldRotation {
        x: first_radius * second_angle.sin(),
        y: first_radius * second_angle.cos(),
        z: second_radius * third_angle.sin(),
        w: second_radius * third_angle.cos(),
    }
}

fn sample_playable_region_placement(
    world_seed: u64,
    settings: GlobalUniverseSettings,
) -> Result<PlayableRegionPlacement, GlobalUniverseGenerationError> {
    let range = settings.starfield_generation().origin_distance_from_sol_m;
    let mut rng =
        ChaCha8Rng::seed_from_u64(derive_seed(world_seed, PLAYABLE_REGION_PLACEMENT_DOMAIN, 0));
    let angle_rad = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let distance_m = if range.min_m == range.max_m {
        range.min_m
    } else {
        rng.random_range(range.min_m..=range.max_m)
    };
    let earth_to_center_m = StarfieldOffsetM::new(
        angle_rad.cos() * distance_m,
        angle_rad.sin() * distance_m,
        0.0,
    );
    PlayableRegionPlacement::new(earth_to_center_m)
        .map_err(GlobalUniverseGenerationError::InvalidPlayableRegionPlacement)
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlobalCatalogGenerationError {
    InvalidSettings(GlobalUniverseError),
    CatalogAllocationFailed(u32),
    CatalogIndexOutOfRange {
        index: u32,
        count: u32,
    },
    SystemGeneration {
        catalog_index: u32,
        system_id: SystemId,
        error: GenerationError,
    },
    InvalidGeneratedLocalization {
        catalog_index: u32,
        system_id: SystemId,
        error: super::SystemLocalizationError,
    },
    InvalidGeneratedRecord {
        catalog_index: u32,
        system_id: SystemId,
        error: GlobalUniverseError,
    },
    DuplicateGeneratedSystemId {
        catalog_index: u32,
        system_id: SystemId,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum GlobalUniverseGenerationError {
    InvalidSettings(GlobalUniverseError),
    InvalidPlayableRegionPlacement(GlobalUniverseError),
    StarfieldGeneration(StarfieldSettingsError),
    CatalogGeneration(GlobalCatalogGenerationError),
    UniverseConstruction(GlobalUniverseError),
}

impl fmt::Display for GlobalUniverseGenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSettings(error)
            | Self::InvalidPlayableRegionPlacement(error)
            | Self::UniverseConstruction(error) => error.fmt(formatter),
            Self::StarfieldGeneration(error) => {
                write!(formatter, "starfield generation failed: {error}")
            }
            Self::CatalogGeneration(error) => {
                write!(
                    formatter,
                    "global system catalog generation failed: {error}"
                )
            }
        }
    }
}

impl std::error::Error for GlobalUniverseGenerationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidSettings(error)
            | Self::InvalidPlayableRegionPlacement(error)
            | Self::UniverseConstruction(error) => Some(error),
            Self::StarfieldGeneration(error) => Some(error),
            Self::CatalogGeneration(error) => Some(error),
        }
    }
}

impl fmt::Display for GlobalCatalogGenerationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSettings(error) => error.fmt(formatter),
            Self::CatalogAllocationFailed(count) => write!(
                formatter,
                "could not reserve storage for {count} generated system records"
            ),
            Self::CatalogIndexOutOfRange { index, count } => write!(
                formatter,
                "catalog index {index} is outside the configured system count {count}"
            ),
            Self::SystemGeneration {
                catalog_index,
                system_id,
                error,
            } => write!(
                formatter,
                "catalog slot {catalog_index} (system ID {}) generation failed: {error}",
                system_id.0
            ),
            Self::InvalidGeneratedLocalization {
                catalog_index,
                system_id,
                error,
            } => {
                write!(
                    formatter,
                    "catalog slot {catalog_index} (system ID {}) localization is invalid: {error}",
                    system_id.0
                )
            }
            Self::InvalidGeneratedRecord {
                catalog_index,
                system_id,
                error,
            } => write!(
                formatter,
                "catalog slot {catalog_index} (system ID {}) is invalid: {error}",
                system_id.0
            ),
            Self::DuplicateGeneratedSystemId {
                catalog_index,
                system_id,
            } => {
                write!(
                    formatter,
                    "catalog slot {catalog_index} generated duplicate system ID {}",
                    system_id.0
                )
            }
        }
    }
}

impl std::error::Error for GlobalCatalogGenerationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidSettings(error) => Some(error),
            Self::InvalidGeneratedRecord { error, .. } => Some(error),
            Self::SystemGeneration { error, .. } => Some(error),
            Self::InvalidGeneratedLocalization { error, .. } => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
