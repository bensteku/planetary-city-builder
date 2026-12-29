use super::{StarfieldOffsetM, StarfieldOriginPlacement, StarfieldPositionM};
use serde::{Deserialize, Serialize};

/// Stable identity for astronomical fixtures, separate from synthetic source IDs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum StarfieldFixtureId {
    Sol,
    MilkyWayCenter,
    LargeMagellanicCloud,
    SmallMagellanicCloud,
    Andromeda,
    M32,
    M110,
    Triangulum,
    M81,
    M101,
    M51,
    NGC5195,
    NGC253,
    M42,
    M8,
    CarinaNebula,
    Pleiades,
    Hyades,
    OmegaCentauri,
    Coalsack,
    GreatRift,
}

impl StarfieldFixtureId {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Sol => "Sol",
            Self::MilkyWayCenter => "Milky Way center",
            Self::LargeMagellanicCloud => "Large Magellanic Cloud",
            Self::SmallMagellanicCloud => "Small Magellanic Cloud",
            Self::Andromeda => "Andromeda Galaxy",
            Self::M32 => "M32",
            Self::M110 => "M110",
            Self::Triangulum => "Triangulum Galaxy",
            Self::M81 => "Bode's Galaxy (M81)",
            Self::M101 => "Pinwheel Galaxy (M101)",
            Self::M51 => "Whirlpool Galaxy (M51)",
            Self::NGC5195 => "NGC 5195",
            Self::NGC253 => "Sculptor Galaxy (NGC 253)",
            Self::M42 => "Orion Nebula (M42)",
            Self::M8 => "Lagoon Nebula (M8)",
            Self::CarinaNebula => "Carina Nebula",
            Self::Pleiades => "Pleiades",
            Self::Hyades => "Hyades",
            Self::OmegaCentauri => "Omega Centauri",
            Self::Coalsack => "Coalsack",
            Self::GreatRift => "Great Rift",
        }
    }
}

/// Placeholder representation category for later visual work. This does not select a renderer.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StarfieldFixtureRepresentation {
    PointPlaceholder,
    ExtendedPlaceholder,
}

/// A fixed astronomical object position in the generated starfield frame.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldFixture {
    pub id: StarfieldFixtureId,
    pub position_m: StarfieldPositionM,
    pub representation: StarfieldFixtureRepresentation,
}

#[derive(Clone, Copy)]
struct FixtureDefinition {
    id: StarfieldFixtureId,
    galactic_longitude_deg: f64,
    galactic_latitude_deg: f64,
    distance_from_sol_pc: f64,
    representation: StarfieldFixtureRepresentation,
}

// Position values are fixed fixture data only. Synthetic population sampling stores no catalog
// positions. Galactic coordinates use the frame convention documented by StarfieldPositionM.
const FIXTURE_DEFINITIONS: [FixtureDefinition; 21] = [
    FixtureDefinition {
        id: StarfieldFixtureId::Sol,
        galactic_longitude_deg: 0.0,
        galactic_latitude_deg: 0.0,
        distance_from_sol_pc: 0.0,
        representation: StarfieldFixtureRepresentation::PointPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::MilkyWayCenter,
        galactic_longitude_deg: 0.0,
        galactic_latitude_deg: 0.0,
        distance_from_sol_pc: 8_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::LargeMagellanicCloud,
        galactic_longitude_deg: 280.4652,
        galactic_latitude_deg: -32.8884,
        distance_from_sol_pc: 50_620.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::SmallMagellanicCloud,
        galactic_longitude_deg: 302.8084,
        galactic_latitude_deg: -44.3277,
        distance_from_sol_pc: 60_750.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::Andromeda,
        galactic_longitude_deg: 121.1743,
        galactic_latitude_deg: -21.5733,
        distance_from_sol_pc: 778_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M32,
        galactic_longitude_deg: 121.1500,
        galactic_latitude_deg: -21.9763,
        distance_from_sol_pc: 785_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M110,
        galactic_longitude_deg: 120.7000,
        galactic_latitude_deg: -21.1000,
        distance_from_sol_pc: 824_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::Triangulum,
        galactic_longitude_deg: 133.6102,
        galactic_latitude_deg: -31.3307,
        distance_from_sol_pc: 809_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M81,
        galactic_longitude_deg: 142.0918,
        galactic_latitude_deg: 40.9001,
        distance_from_sol_pc: 3_600_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M101,
        galactic_longitude_deg: 102.0370,
        galactic_latitude_deg: 59.7714,
        distance_from_sol_pc: 6_400_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M51,
        galactic_longitude_deg: 104.8515,
        galactic_latitude_deg: 68.5607,
        distance_from_sol_pc: 8_000_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::NGC5195,
        galactic_longitude_deg: 104.8818,
        galactic_latitude_deg: 68.4880,
        distance_from_sol_pc: 8_000_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::NGC253,
        galactic_longitude_deg: 97.3638,
        galactic_latitude_deg: -87.9645,
        distance_from_sol_pc: 4_000_000.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M42,
        galactic_longitude_deg: 209.01,
        galactic_latitude_deg: -19.4,
        distance_from_sol_pc: 460.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::M8,
        galactic_longitude_deg: 5.9575,
        galactic_latitude_deg: -1.1667,
        distance_from_sol_pc: 1_595.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::CarinaNebula,
        galactic_longitude_deg: 287.60158,
        galactic_latitude_deg: -0.64452,
        distance_from_sol_pc: 2_300.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::Pleiades,
        galactic_longitude_deg: 166.199,
        galactic_latitude_deg: -23.489,
        distance_from_sol_pc: 135.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::Hyades,
        galactic_longitude_deg: 180.058,
        galactic_latitude_deg: -22.349,
        distance_from_sol_pc: 47.5,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::OmegaCentauri,
        galactic_longitude_deg: 309.10202,
        galactic_latitude_deg: 14.96833,
        distance_from_sol_pc: 5_200.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::Coalsack,
        galactic_longitude_deg: 303.0,
        galactic_latitude_deg: -1.0,
        distance_from_sol_pc: 180.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
    FixtureDefinition {
        id: StarfieldFixtureId::GreatRift,
        galactic_longitude_deg: 35.0,
        galactic_latitude_deg: 0.0,
        distance_from_sol_pc: 500.0,
        representation: StarfieldFixtureRepresentation::ExtendedPlaceholder,
    },
];

/// Meters per parsec; input parsecs are converted to physical meters for starfield positions.
const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;

pub(super) fn generate_starfield_fixtures(
    playable_region_origin: StarfieldOriginPlacement,
) -> Vec<StarfieldFixture> {
    // Fixture catalog positions stay Sol-relative; the generated playable-region origin is an
    // explicit input so the realized fixture frame follows each save's provisional placement.
    FIXTURE_DEFINITIONS
        .iter()
        .map(|definition| {
            let source_from_sol = definition.position_from_sol_m();
            StarfieldFixture {
                id: definition.id,
                position_m: StarfieldPositionM::new(
                    source_from_sol.x_m - playable_region_origin.sol_to_origin_m.x_m,
                    source_from_sol.y_m - playable_region_origin.sol_to_origin_m.y_m,
                    source_from_sol.z_m - playable_region_origin.sol_to_origin_m.z_m,
                ),
                representation: definition.representation,
            }
        })
        .collect()
}

impl FixtureDefinition {
    fn position_from_sol_m(self) -> StarfieldOffsetM {
        let distance_m = self.distance_from_sol_pc * METERS_PER_PARSEC;
        let longitude_rad = self.galactic_longitude_deg.to_radians();
        let latitude_rad = self.galactic_latitude_deg.to_radians();
        let cos_latitude = latitude_rad.cos();

        StarfieldOffsetM::new(
            distance_m * cos_latitude * longitude_rad.cos(),
            distance_m * cos_latitude * longitude_rad.sin(),
            distance_m * latitude_rad.sin(),
        )
    }
}
