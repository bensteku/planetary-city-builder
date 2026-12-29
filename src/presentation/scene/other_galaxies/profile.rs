use crate::starfield::{StarfieldFixtureId, StarfieldOffsetM};

mod cloud_detail;
mod gas;
mod mesh;

pub(super) use mesh::profile_mesh;

#[derive(Clone, Copy)]
pub(super) enum GalaxyAppearance {
    CompactElliptical,
    DiffuseElliptical,
    LooseSpiral,
    LargeMagellanic,
    SmallMagellanic,
}

#[derive(Clone, Copy)]
pub(super) struct GalaxyProfile {
    pub(super) id: StarfieldFixtureId,
    /// Projected major diameter in parsecs, used as physical presentation extent.
    pub(super) major_diameter_pc: f64,
    /// Projected minor diameter in parsecs, used as physical presentation extent.
    pub(super) minor_diameter_pc: f64,
    /// Unit direction in the fixed Galactic frame, tangent to the fixture sightline.
    pub(super) major_axis_starfield: StarfieldOffsetM,
    pub(super) appearance: GalaxyAppearance,
}

// Angular spans are converted to physical presentation extents at the adopted fixture distances:
// M32 8x6 arcmin, M110 19.5x11.5 arcmin, M33 73x45 arcmin, LMC 10x8 degrees, SMC 5.3x3.1 degrees.
// Position angles are measured east from north in the equatorial frame, then converted to Galactic.
pub(super) const GALAXY_PROFILES: [GalaxyProfile; 5] = [
    GalaxyProfile {
        id: StarfieldFixtureId::M32,
        major_diameter_pc: 1_827.0,
        minor_diameter_pc: 1_370.0,
        major_axis_starfield: StarfieldOffsetM::new(
            -0.229_425_713_0,
            -0.525_106_776_7,
            -0.819_528_349_3,
        ),
        appearance: GalaxyAppearance::CompactElliptical,
    },
    GalaxyProfile {
        id: StarfieldFixtureId::M110,
        major_diameter_pc: 4_674.0,
        minor_diameter_pc: 2_756.0,
        major_axis_starfield: StarfieldOffsetM::new(
            0.072_574_756_0,
            -0.372_901_885_9,
            -0.925_028_155_4,
        ),
        appearance: GalaxyAppearance::DiffuseElliptical,
    },
    GalaxyProfile {
        id: StarfieldFixtureId::Triangulum,
        major_diameter_pc: 17_180.0,
        minor_diameter_pc: 10_590.0,
        major_axis_starfield: StarfieldOffsetM::new(
            -0.500_774_971_5,
            0.225_547_834_4,
            0.835_674_938_2,
        ),
        appearance: GalaxyAppearance::LooseSpiral,
    },
    GalaxyProfile {
        id: StarfieldFixtureId::LargeMagellanicCloud,
        major_diameter_pc: 8_857.0,
        minor_diameter_pc: 7_079.0,
        // Approximate disk line-of-nodes orientation; the observed LMC disk is warped and twisted.
        major_axis_starfield: StarfieldOffsetM::new(
            0.730_067_310_4,
            -0.276_187_396_1,
            0.625_077_790_8,
        ),
        appearance: GalaxyAppearance::LargeMagellanic,
    },
    GalaxyProfile {
        id: StarfieldFixtureId::SmallMagellanicCloud,
        major_diameter_pc: 5_624.0,
        minor_diameter_pc: 3_288.0,
        // The SMC has no clean disk axis; this is a visual orientation for its irregular body.
        major_axis_starfield: StarfieldOffsetM::new(
            -0.864_195_367_4,
            0.026_434_741_9,
            -0.502_461_512_3,
        ),
        appearance: GalaxyAppearance::SmallMagellanic,
    },
];
