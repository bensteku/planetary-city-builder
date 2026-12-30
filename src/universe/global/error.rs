use std::fmt;

use super::SystemLocalizationError;
use crate::starfield::StarfieldSettingsError;
use crate::universe::model::{GenerationConfigError, SystemId};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GlobalUniverseError {
    EmptyCatalog,
    EmptyCatalogLimit,
    CatalogLimitExceedsAbsoluteMaximum {
        limit: u32,
        maximum: u32,
    },
    CatalogRetainedRecordBudgetExceeded {
        estimated_bytes: u64,
        budget_bytes: u64,
    },
    CatalogWorkBudgetExceeded {
        estimated_work_units: u64,
        budget_work_units: u64,
    },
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
            Self::CatalogLimitExceedsAbsoluteMaximum { limit, maximum } => write!(
                formatter,
                "global system catalog limit {limit} exceeds the application maximum {maximum}"
            ),
            Self::CatalogRetainedRecordBudgetExceeded {
                estimated_bytes,
                budget_bytes,
            } => write!(
                formatter,
                "estimated global catalog record storage {estimated_bytes} bytes exceeds the {budget_bytes}-byte budget"
            ),
            Self::CatalogWorkBudgetExceeded {
                estimated_work_units,
                budget_work_units,
            } => write!(
                formatter,
                "estimated global catalog work {estimated_work_units} units exceeds the {budget_work_units}-unit budget"
            ),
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
