use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MinorMoonMaterial {
    PorousIce,
    IceRockMixture,
    CarbonaceousRock,
    SilicateRock,
    MetalRichRock,
}

impl MinorMoonMaterial {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PorousIce => "porous_ice",
            Self::IceRockMixture => "ice_rock_mixture",
            Self::CarbonaceousRock => "carbonaceous_rock",
            Self::SilicateRock => "silicate_rock",
            Self::MetalRichRock => "metal_rich_rock",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MinorMoonOrbitClass {
    RingPlane,
    Regular,
    Irregular,
}

impl MinorMoonOrbitClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RingPlane => "ring_plane",
            Self::Regular => "regular",
            Self::Irregular => "irregular",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MinorMoonProperties {
    pub material: MinorMoonMaterial,
    pub orbit_class: MinorMoonOrbitClass,
    #[serde(default)]
    pub is_synchronous: bool,
}
