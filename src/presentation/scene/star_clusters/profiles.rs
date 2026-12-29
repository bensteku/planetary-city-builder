use crate::starfield::StarfieldFixtureId;

#[derive(Clone, Copy)]
pub(super) struct ClusterProfile {
    pub(super) id: StarfieldFixtureId,
    pub(super) member_count: usize,
    pub(super) major_radius_arcmin: f64,
    pub(super) minor_radius_arcmin: f64,
    pub(super) radial_exponent: f64,
    pub(super) magnitude_min_g: f64,
    pub(super) magnitude_range_g: f64,
    pub(super) magnitude_offset_g: f64,
    pub(super) bp_rp_min: f64,
    pub(super) bp_rp_range: f64,
    pub(super) seed: u64,
}

pub(super) const CLUSTER_PROFILES: [ClusterProfile; 3] = [
    ClusterProfile {
        id: StarfieldFixtureId::Pleiades,
        member_count: 18,
        major_radius_arcmin: 55.0,
        minor_radius_arcmin: 48.0,
        radial_exponent: 0.65,
        magnitude_min_g: 3.2,
        magnitude_range_g: 5.2,
        magnitude_offset_g: 4.0,
        bp_rp_min: -0.18,
        bp_rp_range: 0.72,
        seed: 0x4d45_504c_4549_4144,
    },
    ClusterProfile {
        id: StarfieldFixtureId::Hyades,
        member_count: 22,
        major_radius_arcmin: 165.0,
        minor_radius_arcmin: 132.0,
        radial_exponent: 0.52,
        magnitude_min_g: 3.5,
        magnitude_range_g: 5.8,
        magnitude_offset_g: 4.0,
        bp_rp_min: 0.40,
        bp_rp_range: 0.98,
        seed: 0x4859_4144_4553_434c,
    },
    ClusterProfile {
        id: StarfieldFixtureId::OmegaCentauri,
        member_count: 28,
        major_radius_arcmin: 18.15,
        minor_radius_arcmin: 18.15,
        radial_exponent: 0.86,
        magnitude_min_g: 7.0,
        magnitude_range_g: 4.0,
        magnitude_offset_g: 1.5,
        bp_rp_min: 0.55,
        bp_rp_range: 0.95,
        seed: 0x4f4d_4547_4143_454e,
    },
];
