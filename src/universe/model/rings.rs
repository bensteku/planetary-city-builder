use serde::{Deserialize, Serialize};

pub const RING_PROFILE_VERSION: u32 = 1;
/// Maximum number of generated gaps retained by one ring profile.
pub const MAX_RING_GAPS: u8 = 4;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RingMaterial {
    WaterIce,
    SilicateRock,
    DustyMix,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RingGap {
    /// Radial interval relative to the complete ring width, in [0, 1].
    pub inner_fraction: f32,
    pub outer_fraction: f32,
    /// Residual normal optical depth relative to the surrounding profile.
    pub residual_optical_depth: f32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RingSystemProfile {
    pub seed: u64,
    pub version: u32,
    pub inner_radius_m: f64,
    pub outer_radius_m: f64,
    /// Fluid Roche estimate for this host and sampled material density.
    pub roche_radius_m: f64,
    pub hill_radius_m: f64,
    /// Conservative outer bound used during generation (0.3 of the Hill radius).
    pub stable_outer_bound_m: f64,
    pub material: RingMaterial,
    pub material_density_kg_m3: f64,
    pub color_srgb: [f32; 3],
    pub normal_optical_depth: f32,
    pub roughness: f32,
    pub grain_scale_radial_fraction: f32,
    pub clump_strength: f32,
    /// Virtual facet slope for shader shading; it is not geometric disk thickness.
    pub facet_slope_rad: f32,
    pub gaps: Vec<RingGap>,
    pub phase_at_epoch_rad: f64,
    /// Derived Keplerian angular speed at the geometric-mean ring radius.
    pub reference_mean_motion_rad_s: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RingGenerationOutcome {
    NoOccurrence {
        occurrence_probability: f64,
        occurrence_draw: f64,
    },
    NoStableRegion {
        occurrence_probability: f64,
        occurrence_draw: Option<f64>,
        forced: bool,
        material: RingMaterial,
        material_density_kg_m3: f64,
        normal_optical_depth: f32,
        roche_radius_m: f64,
        hill_radius_m: f64,
        stable_outer_bound_m: f64,
        inner_radius_m: f64,
        maximum_outer_radius_m: f64,
    },
    Generated {
        occurrence_probability: f64,
        occurrence_draw: Option<f64>,
        forced: bool,
        profile: RingSystemProfile,
    },
}
