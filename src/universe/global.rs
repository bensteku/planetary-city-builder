use std::collections::BTreeMap;
use std::fmt;

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use crate::starfield::{
    GeneratedStarfield, StarfieldFrameError, StarfieldOffsetM, StarfieldPositionM,
    StarfieldRotation, StarfieldSettingsError, StarfieldViewInput,
};

use super::model::{GeneratedSystem, GenerationConfig, GenerationConfigError, SystemId};

mod generation;
pub use generation::{
    GlobalCatalogGenerationError, GlobalUniverseGenerationError, generate_global_system_catalog,
    generate_global_system_record, generate_global_universe,
};

pub const GLOBAL_UNIVERSE_GENERATOR_VERSION: u32 = 1;

/// World-construction inputs. `maximum_system_count` bounds the complete runtime catalog.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalUniverseSettings {
    /// Exact number of generated systems in the catalog.
    system_count: u32,
    /// Catalog allocation and generation bound for this world.
    maximum_system_count: u32,
    system_generation: GenerationConfig,
    /// The origin-distance range places the starfield and playable region relative to the
    /// virtual Earth/Sol anchor; it does not create an Earth or Sol system record.
    starfield_generation: crate::starfield::StarfieldGenerationSettings,
}

impl GlobalUniverseSettings {
    pub fn new(
        system_count: u32,
        maximum_system_count: u32,
        system_generation: GenerationConfig,
        starfield_generation: crate::starfield::StarfieldGenerationSettings,
    ) -> Result<Self, GlobalUniverseError> {
        let system_generation = normalize_system_generation(system_generation)
            .map_err(GlobalUniverseError::InvalidSystemGenerationSettings)?;
        let settings = Self {
            system_count,
            maximum_system_count,
            system_generation,
            starfield_generation,
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn system_count(self) -> u32 {
        self.system_count
    }

    pub fn maximum_system_count(self) -> u32 {
        self.maximum_system_count
    }

    pub fn system_generation(&self) -> &GenerationConfig {
        &self.system_generation
    }

    pub fn starfield_generation(self) -> crate::starfield::StarfieldGenerationSettings {
        self.starfield_generation
    }

    pub fn validate(self) -> Result<(), GlobalUniverseError> {
        if self.system_count == 0 {
            return Err(GlobalUniverseError::EmptyCatalog);
        }
        if self.maximum_system_count == 0 {
            return Err(GlobalUniverseError::EmptyCatalogLimit);
        }
        if self.system_count > self.maximum_system_count {
            return Err(GlobalUniverseError::SystemCountExceedsLimit {
                count: self.system_count as usize,
                limit: self.maximum_system_count,
            });
        }
        if normalize_system_generation(self.system_generation)
            .map_err(GlobalUniverseError::InvalidSystemGenerationSettings)?
            != self.system_generation
        {
            return Err(GlobalUniverseError::SystemGenerationSettingsNotNormalized);
        }
        self.starfield_generation
            .validate()
            .map_err(GlobalUniverseError::InvalidStarfieldSettings)
    }
}

fn normalize_system_generation(
    config: GenerationConfig,
) -> Result<GenerationConfig, GenerationConfigError> {
    let resolved = config.resolve()?;
    Ok(GenerationConfig {
        star_like_object_fixture: resolved.star_like_object_fixture,
        star_like_object_weights: resolved.star_like_object_weights,
        accretion_disks: resolved.accretion_disks,
        profile_weights: resolved.profile_weights,
        stellar_population: resolved.stellar_population,
        overrides: config.overrides,
        gas_giant_appearance: resolved.gas_giant_appearance,
        minor_moons: resolved.minor_moons,
        habitability_screen: resolved.habitability_screen,
    })
}

/// System placement in the starfield-origin frame, independent of system-local physical positions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SystemLocalization {
    position_m: StarfieldPositionM,
    system_to_starfield_rotation: StarfieldRotation,
}

impl SystemLocalization {
    pub fn new(
        position_m: StarfieldPositionM,
        system_to_starfield_rotation: StarfieldRotation,
    ) -> Result<Self, SystemLocalizationError> {
        let localization = Self {
            position_m,
            system_to_starfield_rotation,
        };
        localization.validate()?;
        Ok(localization)
    }

    pub fn position_m(self) -> StarfieldPositionM {
        self.position_m
    }

    pub fn system_to_starfield_rotation(self) -> StarfieldRotation {
        self.system_to_starfield_rotation
    }

    pub fn starfield_view_input(self) -> StarfieldViewInput {
        StarfieldViewInput {
            observer_position_m: self.position_m,
            system_to_starfield_rotation: self.system_to_starfield_rotation,
        }
    }

    pub fn validate(self) -> Result<(), SystemLocalizationError> {
        if self.position_m.distance_from_origin_m().is_none() {
            return Err(SystemLocalizationError::InvalidPosition);
        }
        self.system_to_starfield_rotation
            .validate()
            .map_err(SystemLocalizationError::InvalidOrientation)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SystemLocalizationError {
    InvalidPosition,
    InvalidOrientation(StarfieldFrameError),
}

impl fmt::Display for SystemLocalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPosition => formatter.write_str(
                "global system position must contain finite, representable meter coordinates",
            ),
            Self::InvalidOrientation(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for SystemLocalizationError {}

/// Generated displacement from the virtual Earth/Sol anchor to the playable-region center, in meters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PlayableRegionPlacement {
    earth_to_center_m: StarfieldOffsetM,
}

impl PlayableRegionPlacement {
    pub fn new(earth_to_center_m: StarfieldOffsetM) -> Result<Self, GlobalUniverseError> {
        if earth_to_center_m.length_m().is_none() {
            return Err(GlobalUniverseError::InvalidPlayableRegionPlacement);
        }
        Ok(Self { earth_to_center_m })
    }

    pub fn earth_to_center_m(self) -> StarfieldOffsetM {
        self.earth_to_center_m
    }
}

/// Complete generated system data and its independent global/interstellar localization.
#[derive(Debug, PartialEq)]
pub struct GlobalSystemRecord {
    system: super::model::GeneratedSystem,
    localization: SystemLocalization,
}

impl GlobalSystemRecord {
    pub fn new(
        system: super::model::GeneratedSystem,
        localization: SystemLocalization,
    ) -> Result<Self, GlobalUniverseError> {
        localization.validate().map_err(|error| {
            GlobalUniverseError::InvalidSystemLocalization {
                id: system.id,
                error,
            }
        })?;
        Ok(Self {
            system,
            localization,
        })
    }

    pub fn id(&self) -> SystemId {
        self.system.id
    }

    pub fn system(&self) -> &super::model::GeneratedSystem {
        &self.system
    }

    pub fn localization(&self) -> SystemLocalization {
        self.localization
    }
}

/// Authoritative generated world data. ECS entities and scene resources remain transient.
#[derive(Debug, PartialEq, Resource)]
pub struct GlobalUniverse {
    generator_version: u32,
    world_seed: u64,
    settings: GlobalUniverseSettings,
    systems: BTreeMap<SystemId, GlobalSystemRecord>,
    starfield: GeneratedStarfield,
    playable_region_placement: PlayableRegionPlacement,
}

impl GlobalUniverse {
    pub fn new(
        world_seed: u64,
        settings: GlobalUniverseSettings,
        systems: Vec<GlobalSystemRecord>,
        starfield: GeneratedStarfield,
        playable_region_placement: PlayableRegionPlacement,
    ) -> Result<Self, GlobalUniverseError> {
        settings.validate()?;
        if systems.len() > settings.maximum_system_count as usize {
            return Err(GlobalUniverseError::SystemCountExceedsLimit {
                count: systems.len(),
                limit: settings.maximum_system_count,
            });
        }
        if systems.len() != settings.system_count as usize {
            return Err(GlobalUniverseError::CatalogCountMismatch {
                actual: systems.len(),
                expected: settings.system_count,
            });
        }
        if starfield.settings != settings.starfield_generation {
            return Err(GlobalUniverseError::StarfieldSettingsMismatch);
        }
        if starfield.origin_placement.sol_to_origin_m != playable_region_placement.earth_to_center_m
        {
            return Err(GlobalUniverseError::PlayableRegionPlacementMismatch);
        }
        starfield
            .validate()
            .map_err(GlobalUniverseError::InvalidStarfieldData)?;

        let mut catalog = BTreeMap::new();
        for system in systems {
            system.localization.validate().map_err(|error| {
                GlobalUniverseError::InvalidSystemLocalization {
                    id: system.id(),
                    error,
                }
            })?;
            let id = system.id();
            if !settings
                .starfield_generation
                .bounds
                .contains_playable_position(system.localization.position_m)
            {
                return Err(GlobalUniverseError::SystemOutsidePlayableBounds(id));
            }
            if catalog.insert(id, system).is_some() {
                return Err(GlobalUniverseError::DuplicateSystemId(id));
            }
        }

        Ok(Self {
            generator_version: GLOBAL_UNIVERSE_GENERATOR_VERSION,
            world_seed,
            settings,
            systems: catalog,
            starfield,
            playable_region_placement,
        })
    }

    pub fn generator_version(&self) -> u32 {
        self.generator_version
    }

    pub fn world_seed(&self) -> u64 {
        self.world_seed
    }

    pub fn settings(&self) -> GlobalUniverseSettings {
        self.settings
    }

    pub fn system_count(&self) -> usize {
        self.systems.len()
    }

    pub fn system(&self, id: SystemId) -> Option<&GlobalSystemRecord> {
        self.systems.get(&id)
    }

    pub(crate) fn replace_system_data(
        &mut self,
        system: GeneratedSystem,
    ) -> Result<(), GlobalUniverseError> {
        let id = system.id;
        let existing = self
            .systems
            .get_mut(&id)
            .ok_or(GlobalUniverseError::UnknownSystemId(id))?;
        *existing = GlobalSystemRecord::new(system, existing.localization)?;
        Ok(())
    }

    pub fn systems(&self) -> impl ExactSizeIterator<Item = &GlobalSystemRecord> {
        self.systems.values()
    }

    pub fn starfield(&self) -> &GeneratedStarfield {
        &self.starfield
    }

    pub fn playable_region_placement(&self) -> PlayableRegionPlacement {
        self.playable_region_placement
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GlobalUniverseError {
    EmptyCatalog,
    EmptyCatalogLimit,
    InvalidSystemGenerationSettings(GenerationConfigError),
    SystemGenerationSettingsNotNormalized,
    InvalidStarfieldSettings(StarfieldSettingsError),
    InvalidStarfieldData(StarfieldSettingsError),
    InvalidPlayableRegionPlacement,
    SystemCountExceedsLimit {
        count: usize,
        limit: u32,
    },
    CatalogCountMismatch {
        actual: usize,
        expected: u32,
    },
    StarfieldSettingsMismatch,
    PlayableRegionPlacementMismatch,
    UnknownSystemId(SystemId),
    InvalidSystemLocalization {
        id: SystemId,
        error: SystemLocalizationError,
    },
    SystemOutsidePlayableBounds(SystemId),
    DuplicateSystemId(SystemId),
}

impl fmt::Display for GlobalUniverseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCatalog => formatter.write_str("global system catalog must not be empty"),
            Self::EmptyCatalogLimit => {
                formatter.write_str("global system catalog limit must be greater than zero")
            }
            Self::InvalidSystemGenerationSettings(error) => {
                write!(formatter, "invalid system generation settings: {error}")
            }
            Self::SystemGenerationSettingsNotNormalized => formatter.write_str(
                "global system generation settings must use their normalized representation",
            ),
            Self::InvalidStarfieldSettings(error) => {
                write!(formatter, "invalid starfield generation settings: {error}")
            }
            Self::InvalidStarfieldData(error) => {
                write!(formatter, "invalid generated starfield data: {error}")
            }
            Self::InvalidPlayableRegionPlacement => formatter.write_str(
                "Earth-relative playable-region displacement must contain finite, representable meter coordinates",
            ),
            Self::SystemCountExceedsLimit { count, limit } => write!(
                formatter,
                "system catalog contains {count} records, exceeding its configured limit {limit}"
            ),
            Self::CatalogCountMismatch { actual, expected } => write!(
                formatter,
                "system catalog contains {actual} records, but settings require {expected}"
            ),
            Self::StarfieldSettingsMismatch => formatter.write_str(
                "generated starfield settings do not match global universe settings",
            ),
            Self::PlayableRegionPlacementMismatch => formatter.write_str(
                "playable-region placement does not match the virtual starfield anchor",
            ),
            Self::UnknownSystemId(id) => {
                write!(formatter, "global system catalog has no system with ID {}", id.0)
            }
            Self::InvalidSystemLocalization { id, error } => {
                write!(formatter, "system {} has invalid localization: {error}", id.0)
            }
            Self::SystemOutsidePlayableBounds(id) => write!(
                formatter,
                "system {} is outside the configured playable-region sphere",
                id.0
            ),
            Self::DuplicateSystemId(id) => {
                write!(formatter, "system catalog contains duplicate system ID {}", id.0)
            }
        }
    }
}

impl std::error::Error for GlobalUniverseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidSystemGenerationSettings(error) => Some(error),
            Self::InvalidStarfieldSettings(error) | Self::InvalidStarfieldData(error) => {
                Some(error)
            }
            Self::InvalidSystemLocalization { error, .. } => Some(error),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
