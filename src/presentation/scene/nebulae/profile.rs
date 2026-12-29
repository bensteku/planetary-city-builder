use crate::starfield::{StarfieldFixtureId, StarfieldOffsetM};

mod mesh;

pub(super) use mesh::nebula_mesh;

#[derive(Clone, Copy)]
pub(super) enum NebulaAppearance {
    Orion,
    Lagoon,
    Carina,
}

#[derive(Clone, Copy)]
pub(super) struct NebulaProfile {
    pub(super) id: StarfieldFixtureId,
    /// Projected visible extent in parsecs, derived from angular size and fixture distance.
    pub(super) major_diameter_pc: f64,
    pub(super) minor_diameter_pc: f64,
    /// Unit tangent to the sightline in the fixed Galactic frame.
    pub(super) major_axis_starfield: StarfieldOffsetM,
    pub(super) appearance: NebulaAppearance,
    /// Relative surface-brightness fit from integrated visual magnitude and angular area.
    pub(super) surface_brightness_scale: f32,
}

// Approximate visible extents: M42 85x60 arcmin at 460 pc, M8 90x40 arcmin at 1,595 pc,
// Carina 2.3x1.8 degrees at 2,300 pc. Optical color and brightness are intentionally subdued.
pub(super) const NEBULA_PROFILES: [NebulaProfile; 3] = [
    NebulaProfile {
        id: StarfieldFixtureId::M42,
        major_diameter_pc: 11.4,
        minor_diameter_pc: 8.0,
        major_axis_starfield: StarfieldOffsetM::new(
            0.137_515_087_1,
            -0.732_294_414_6,
            0.666_959_137_6,
        ),
        appearance: NebulaAppearance::Orion,
        surface_brightness_scale: 1.0,
    },
    NebulaProfile {
        id: StarfieldFixtureId::M8,
        major_diameter_pc: 41.8,
        minor_diameter_pc: 18.6,
        major_axis_starfield: StarfieldOffsetM::new(-0.103_790_733_1, 0.994_599_157_3, 0.0),
        appearance: NebulaAppearance::Lagoon,
        surface_brightness_scale: 0.22,
    },
    NebulaProfile {
        id: StarfieldFixtureId::CarinaNebula,
        major_diameter_pc: 92.3,
        minor_diameter_pc: 72.3,
        major_axis_starfield: StarfieldOffsetM::new(0.953_182_329_2, 0.302_396_176_0, 0.0),
        appearance: NebulaAppearance::Carina,
        surface_brightness_scale: 0.16,
    },
];
