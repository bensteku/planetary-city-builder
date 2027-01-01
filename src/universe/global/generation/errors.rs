use std::fmt;

use crate::starfield::StarfieldSettingsError;

use super::super::super::generation::GenerationError;
use super::super::super::model::SystemId;
use super::super::{GlobalUniverseError, SystemLocalizationError};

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
        error: SystemLocalizationError,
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
            } => write!(
                formatter,
                "catalog slot {catalog_index} (system ID {}) localization is invalid: {error}",
                system_id.0
            ),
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
            } => write!(
                formatter,
                "catalog slot {catalog_index} generated duplicate system ID {}",
                system_id.0
            ),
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
