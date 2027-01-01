use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::constants::MAX_STARS;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SystemId(pub u64);

impl fmt::Display for SystemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "system-{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BodyPath {
    Star,
    StarCompanion { index: u8 },
    Planet { index: u8 },
    Moon { planet_index: u8, moon_index: u8 },
    MinorMoon { planet_index: u8, minor_index: u16 },
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct BodyId {
    pub system: SystemId,
    pub path: BodyPath,
}

impl BodyId {
    pub const fn star(system: SystemId) -> Self {
        Self {
            system,
            path: BodyPath::Star,
        }
    }

    pub const fn planet(system: SystemId, index: u8) -> Self {
        Self {
            system,
            path: BodyPath::Planet { index },
        }
    }

    pub const fn star_companion(system: SystemId, index: u8) -> Self {
        Self {
            system,
            path: BodyPath::StarCompanion { index },
        }
    }

    pub const fn moon(system: SystemId, planet_index: u8, moon_index: u8) -> Self {
        Self {
            system,
            path: BodyPath::Moon {
                planet_index,
                moon_index,
            },
        }
    }

    pub const fn minor_moon(system: SystemId, planet_index: u8, minor_index: u16) -> Self {
        Self {
            system,
            path: BodyPath::MinorMoon {
                planet_index,
                minor_index,
            },
        }
    }
}

impl fmt::Display for BodyId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.path {
            BodyPath::Star => write!(formatter, "system-{}/star", self.system.0),
            BodyPath::StarCompanion { index } => {
                write!(formatter, "system-{}/star-{index}", self.system.0)
            }
            BodyPath::Planet { index } => {
                write!(formatter, "system-{}/planet-{index}", self.system.0)
            }
            BodyPath::Moon {
                planet_index,
                moon_index,
            } => write!(
                formatter,
                "system-{}/planet-{planet_index}/moon-{moon_index}",
                self.system.0
            ),
            BodyPath::MinorMoon {
                planet_index,
                minor_index,
            } => write!(
                formatter,
                "system-{}/planet-{planet_index}/minor-moon-{minor_index}",
                self.system.0
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseBodyIdError;

impl fmt::Display for ParseBodyIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid body id; expected system-N/star, system-N/planet-N, or a moon path under a planet")
    }
}

impl std::error::Error for ParseBodyIdError {}

impl FromStr for BodyId {
    type Err = ParseBodyIdError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split('/');
        let system = parts
            .next()
            .and_then(|part| part.strip_prefix("system-"))
            .and_then(|number| number.parse::<u64>().ok())
            .map(SystemId)
            .ok_or(ParseBodyIdError)?;
        let path = parts.next().ok_or(ParseBodyIdError)?;

        let body_id = if path == "star" {
            Self::star(system)
        } else if let Some(index) = path
            .strip_prefix("star-")
            .and_then(|number| number.parse::<u8>().ok())
        {
            if index == 0 || index >= MAX_STARS {
                return Err(ParseBodyIdError);
            }
            Self::star_companion(system, index)
        } else if let Some(planet_index) = path
            .strip_prefix("planet-")
            .and_then(|number| number.parse::<u8>().ok())
        {
            match parts.next() {
                None => Self::planet(system, planet_index),
                Some(moon) if moon.starts_with("moon-") => {
                    let moon_index = moon
                        .strip_prefix("moon-")
                        .and_then(|number| number.parse::<u8>().ok())
                        .ok_or(ParseBodyIdError)?;
                    if parts.next().is_some() {
                        return Err(ParseBodyIdError);
                    }
                    Self::moon(system, planet_index, moon_index)
                }
                Some(minor_moon) => {
                    let minor_index = minor_moon
                        .strip_prefix("minor-moon-")
                        .and_then(|number| number.parse::<u16>().ok())
                        .ok_or(ParseBodyIdError)?;
                    if parts.next().is_some() {
                        return Err(ParseBodyIdError);
                    }
                    Self::minor_moon(system, planet_index, minor_index)
                }
            }
        } else {
            return Err(ParseBodyIdError);
        };

        if parts.next().is_some() {
            return Err(ParseBodyIdError);
        }
        Ok(body_id)
    }
}

impl Serialize for BodyId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BodyId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct OrbitalFrameId {
    pub system: SystemId,
    pub index: u8,
}

impl fmt::Display for OrbitalFrameId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "system-{}/frame-{}", self.system.0, self.index)
    }
}
