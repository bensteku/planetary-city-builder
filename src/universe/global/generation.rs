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
    GlobalSystemRecord, GlobalUniverse, GlobalUniverseError, GlobalUniverseSettings,
    PlayableRegionPlacement, SystemLocalization,
};
use crate::universe::SystemId;

const SYSTEM_ID_DOMAIN: u64 = 0x4d32_5359_535f_4944;
const SYSTEM_CONTENT_DOMAIN: u64 = 0x4d32_5359_535f_434f;
const SYSTEM_PLACEMENT_DOMAIN: u64 = 0x4d32_5359_535f_504c;
const SYSTEM_POSITION_FRAME_DOMAIN: u64 = 0x4d32_5359_535f_4652;
const PLAYABLE_REGION_PLACEMENT_DOMAIN: u64 = 0x4d32_504c_4159_4552;
const STARFIELD_DATA_DOMAIN: u64 = 0x4d32_5354_4152_4644;
const SYSTEM_ID_DOMAIN_VERSION: u32 = 1;
const SYSTEM_CONTENT_DOMAIN_VERSION: u32 = 1;
const SYSTEM_PLACEMENT_DOMAIN_VERSION: u32 = 1;
const SYSTEM_POSITION_FRAME_DOMAIN_VERSION: u32 = 1;
const PLAYABLE_REGION_DOMAIN_VERSION: u32 = 1;
const STARFIELD_DATA_DOMAIN_VERSION: u32 = 1;

/// Version of the generated system-position distribution. It changes independently from the
/// system-ID, system-content, playable-region and starfield seed streams.
pub const SYSTEM_POSITION_DISTRIBUTION_VERSION: u32 = 4;
/// Dimensionless X, Y, Z semi-axis ratios applied to the configured playable radius in meters.
/// X is the long axis, Y is intermediate, and Z is the flattened axis in region-local space.
pub const SYSTEM_POSITION_SEMI_AXIS_FACTORS: [f64; 3] = [1.0, 0.72, 0.48];
/// Reference direction for the generated region's long axis in the fixed Galactic frame.
pub const SYSTEM_POSITION_LONG_AXIS_STARFIELD_XYZ: [f64; 3] = [0.0, 1.0, 0.0];
/// Maximum angular tilt, in radians, of the generated region plane from the Galactic XY plane.
pub const MAX_SYSTEM_POSITION_PLANE_TILT_RAD: f64 = 5.0 * std::f64::consts::PI / 180.0;

/// Derive the deterministic small tilt that places the generated region near the Galactic plane.
/// The returned quaternion maps region-local axes into the fixed galactic starfield frame. Its
/// quarter-turn about Galactic Z puts the region's long axis along Galactic +Y, while the
/// world-seeded tilt keeps its flattened plane within the configured angle of Galactic XY.
pub fn system_position_distribution_rotation(world_seed: u64) -> StarfieldRotation {
    let mut rng = ChaCha8Rng::seed_from_u64(derive_seed(
        world_seed,
        SYSTEM_POSITION_FRAME_DOMAIN,
        0,
        SYSTEM_POSITION_FRAME_DOMAIN_VERSION,
    ));
    let tilt_azimuth_rad = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let tilt_cosine = rng.random_range(MAX_SYSTEM_POSITION_PLANE_TILT_RAD.cos()..=1.0);
    let half_tilt_rad = tilt_cosine.acos() * 0.5;
    let half_tilt_sine = half_tilt_rad.sin();

    let tilt = StarfieldRotation {
        x: -tilt_azimuth_rad.sin() * half_tilt_sine,
        y: tilt_azimuth_rad.cos() * half_tilt_sine,
        z: 0.0,
        w: half_tilt_rad.cos(),
    };
    let quarter_turn = std::f64::consts::FRAC_1_SQRT_2;

    // Compose the world-frame tilt after a local-to-Galactic +90-degree Z rotation.
    StarfieldRotation {
        x: quarter_turn * (tilt.x + tilt.y),
        y: quarter_turn * (tilt.y - tilt.x),
        z: quarter_turn * tilt.w,
        w: quarter_turn * tilt.w,
    }
}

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
    let starfield_seed = derive_seed(
        world_seed,
        STARFIELD_DATA_DOMAIN,
        0,
        STARFIELD_DATA_DOMAIN_VERSION,
    );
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
    let position_distribution_rotation = system_position_distribution_rotation(world_seed);
    let mut records = Vec::new();
    records
        .try_reserve_exact(system_count as usize)
        .map_err(|_| GlobalCatalogGenerationError::CatalogAllocationFailed(system_count))?;
    let mut ids = BTreeSet::new();

    for catalog_index in 0..system_count {
        let record = generate_record_for_index(
            world_seed,
            catalog_index,
            settings,
            position_distribution_rotation,
        )?;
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

    generate_record_for_index(
        world_seed,
        catalog_index,
        settings,
        system_position_distribution_rotation(world_seed),
    )
}

fn generate_record_for_index(
    world_seed: u64,
    catalog_index: u32,
    settings: GlobalUniverseSettings,
    position_distribution_rotation: StarfieldRotation,
) -> Result<GlobalSystemRecord, GlobalCatalogGenerationError> {
    let id = system_id_for_index(world_seed, catalog_index);
    let system_seed = derive_seed(
        world_seed,
        SYSTEM_CONTENT_DOMAIN,
        id.0,
        SYSTEM_CONTENT_DOMAIN_VERSION,
    );
    let system =
        generate_system(id, system_seed, settings.system_generation()).map_err(|error| {
            GlobalCatalogGenerationError::SystemGeneration {
                catalog_index,
                system_id: id,
                error,
            }
        })?;

    let mut placement_rng = ChaCha8Rng::seed_from_u64(derive_seed(
        world_seed,
        SYSTEM_PLACEMENT_DOMAIN,
        id.0,
        SYSTEM_PLACEMENT_DOMAIN_VERSION,
    ));
    let bounds = settings.starfield_generation().bounds;
    let region_local_position =
        sample_position_in_ellipsoid(bounds.playable_radius_m, &mut placement_rng);
    let position_offset = position_distribution_rotation
        .system_to_starfield(StarfieldOffsetM::new(
            region_local_position.x_m,
            region_local_position.y_m,
            region_local_position.z_m,
        ))
        .expect("world-seeded position-distribution rotation is normalized");
    let position_m = StarfieldPositionM::new(
        position_offset.x_m,
        position_offset.y_m,
        position_offset.z_m,
    );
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
    let id = derive_seed(
        world_seed,
        SYSTEM_ID_DOMAIN,
        u64::from(catalog_index),
        SYSTEM_ID_DOMAIN_VERSION,
    );
    SystemId(id.max(1))
}

fn derive_seed(world_seed: u64, domain: u64, stable_identity: u64, domain_version: u32) -> u64 {
    mix64(
        mix64(world_seed ^ 0x4d32_474c_4f42_414c ^ u64::from(domain_version))
            ^ mix64(domain)
            ^ mix64(stable_identity),
    )
}

fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn sample_position_in_ellipsoid(radius_m: f64, rng: &mut ChaCha8Rng) -> StarfieldPositionM {
    let z = rng.random_range(-1.0_f64..1.0);
    let azimuth_rad = rng.random_range(0.0_f64..std::f64::consts::TAU);
    let planar_scale = (1.0 - z * z).sqrt();
    let radial_fraction = rng.random_range(0.0_f64..1.0).cbrt();
    StarfieldPositionM::new(
        radius_m
            * SYSTEM_POSITION_SEMI_AXIS_FACTORS[0]
            * radial_fraction
            * planar_scale
            * azimuth_rad.cos(),
        radius_m
            * SYSTEM_POSITION_SEMI_AXIS_FACTORS[1]
            * radial_fraction
            * planar_scale
            * azimuth_rad.sin(),
        radius_m * SYSTEM_POSITION_SEMI_AXIS_FACTORS[2] * radial_fraction * z,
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
    let mut rng = ChaCha8Rng::seed_from_u64(derive_seed(
        world_seed,
        PLAYABLE_REGION_PLACEMENT_DOMAIN,
        0,
        PLAYABLE_REGION_DOMAIN_VERSION,
    ));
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
