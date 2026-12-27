use std::{error::Error, fmt};

use serde::{Deserialize, Deserializer, Serialize, de};

mod physical;
#[cfg(test)]
mod tests;

pub use physical::{approximate_stellar_classification, effective_temperature_k};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum SpectralClass {
    O,
    B,
    A,
    F,
    G,
    K,
    M,
}

impl fmt::Display for SpectralClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::O => "O",
            Self::B => "B",
            Self::A => "A",
            Self::F => "F",
            Self::G => "G",
            Self::K => "K",
            Self::M => "M",
        })
    }
}

/// A checked MK decimal subtype. The valid inclusive range is 0 through 9.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SpectralSubtype(u8);

impl SpectralSubtype {
    pub fn new(value: u8) -> Result<Self, StellarClassificationError> {
        Self::try_from(value)
    }

    pub const fn value(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for SpectralSubtype {
    type Error = StellarClassificationError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value <= 9 {
            Ok(Self(value))
        } else {
            Err(StellarClassificationError::InvalidSpectralSubtype(value))
        }
    }
}

impl<'de> Deserialize<'de> for SpectralSubtype {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        Self::try_from(value).map_err(de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpectralType {
    pub class: SpectralClass,
    pub subtype: SpectralSubtype,
}

impl SpectralType {
    pub const fn new(class: SpectralClass, subtype: SpectralSubtype) -> Self {
        Self { class, subtype }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum LuminosityClass {
    #[serde(rename = "I")]
    Supergiant,
    #[serde(rename = "II")]
    BrightGiant,
    #[serde(rename = "III")]
    Giant,
    #[serde(rename = "IV")]
    Subgiant,
    #[serde(rename = "V")]
    MainSequence,
}

impl fmt::Display for LuminosityClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Supergiant => "I",
            Self::BrightGiant => "II",
            Self::Giant => "III",
            Self::Subgiant => "IV",
            Self::MainSequence => "V",
        })
    }
}

/// An approximate two-axis MK label; it is not a persisted physical property.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StellarClassification {
    pub spectral_type: SpectralType,
    pub luminosity_class: LuminosityClass,
}

impl StellarClassification {
    pub const fn new(spectral_type: SpectralType, luminosity_class: LuminosityClass) -> Self {
        Self {
            spectral_type,
            luminosity_class,
        }
    }

    /// Checks the ordinary-star population combinations supported by generation.
    pub fn validate_for_generation(self) -> Result<(), StellarClassificationError> {
        let class = self.spectral_type.class;
        let supported = match self.luminosity_class {
            LuminosityClass::MainSequence | LuminosityClass::Subgiant => true,
            LuminosityClass::Giant => match class {
                SpectralClass::A | SpectralClass::F | SpectralClass::G => true,
                SpectralClass::K => self.spectral_type.subtype.value() >= 1,
                SpectralClass::M => self.spectral_type.subtype.value() <= 4,
                SpectralClass::O | SpectralClass::B => true,
            },
            LuminosityClass::Supergiant | LuminosityClass::BrightGiant => true,
        };
        supported.then_some(()).ok_or(
            StellarClassificationError::UnsupportedGenerationCombination {
                spectral_class: class,
                luminosity_class: self.luminosity_class,
            },
        )
    }
}

impl fmt::Display for StellarClassification {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}{} {}",
            self.spectral_type.class,
            self.spectral_type.subtype.value(),
            self.luminosity_class
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StellarClassificationError {
    InvalidSpectralSubtype(u8),
    UnsupportedGenerationCombination {
        spectral_class: SpectralClass,
        luminosity_class: LuminosityClass,
    },
}

impl fmt::Display for StellarClassificationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpectralSubtype(value) => {
                write!(
                    formatter,
                    "MK spectral subtype must be from 0 through 9, got {value}"
                )
            }
            Self::UnsupportedGenerationCombination {
                spectral_class,
                luminosity_class,
            } => write!(
                formatter,
                "{spectral_class} {luminosity_class} is outside the supported ordinary-star generation range"
            ),
        }
    }
}

impl Error for StellarClassificationError {}
