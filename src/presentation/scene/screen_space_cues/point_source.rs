// The actual-system adapter remains unused until multi-system emittance is implemented in Step 6.
#![allow(dead_code)]

use crate::starfield::{StarfieldFixtureId, StarfieldSourceId, SyntheticBackgroundStar};
use crate::universe::{BodyId, SystemId};
use bevy::prelude::{Color, Resource, Vec3};

/// Stable domain identity kept beside the common render input for selection and inspection.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(in crate::presentation) enum PointSourceIdentity {
    SystemBody(BodyId),
    SyntheticBackgroundStar(StarfieldSourceId),
    StarfieldFixture(StarfieldFixtureId),
    ActualSystem(SystemId),
}

/// Renderer-facing, camera-independent input shared by all unresolved point sources.
///
/// `world_position` is in current renderer world coordinates. `linear_color` is unitless linear
/// RGB, `linear_intensity` is a unitless exposure input, and `diameter_px` is a viewport pixel
/// diameter. Domain positions and source-specific brightness calculations stay in adapters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct PointSourceRenderInput {
    pub(in crate::presentation) identity: PointSourceIdentity,
    pub(in crate::presentation) world_position: Vec3,
    pub(in crate::presentation) linear_color: Vec3,
    pub(in crate::presentation) linear_intensity: f32,
    pub(in crate::presentation) diameter_px: f32,
}

/// Current-view candidates supplied by global-starfield or future system-emittance adapters.
/// Separate scan and output budgets bound per-frame work and generated geometry.
#[derive(Resource, Default)]
pub struct DistantPointSourceRenderInputs {
    pub(super) inputs: Vec<PointSourceRenderInput>,
    pub(super) maximum_candidates_examined: usize,
    pub(super) maximum_rendered_cues: usize,
}

impl DistantPointSourceRenderInputs {
    pub(in crate::presentation) fn begin_frame(
        &mut self,
        maximum_candidates_examined: usize,
        maximum_rendered_cues: usize,
    ) {
        self.inputs.clear();
        self.maximum_candidates_examined = maximum_candidates_examined;
        self.maximum_rendered_cues = maximum_rendered_cues;
    }

    pub(in crate::presentation) fn push(&mut self, input: PointSourceRenderInput) -> bool {
        if self.inputs.len() >= self.maximum_candidates_examined {
            return false;
        }
        self.inputs.push(input);
        true
    }
}

impl PointSourceRenderInput {
    pub(in crate::presentation) fn new(
        identity: PointSourceIdentity,
        world_position: Vec3,
        linear_color: Vec3,
        linear_intensity: f32,
        diameter_px: f32,
    ) -> Option<Self> {
        let input = Self {
            identity,
            world_position,
            linear_color,
            linear_intensity,
            diameter_px,
        };
        input.is_valid().then_some(input)
    }

    pub(in crate::presentation) fn is_valid(self) -> bool {
        self.world_position.is_finite()
            && self.linear_color.is_finite()
            && self.linear_color.min_element() >= 0.0
            && self.linear_color.max_element() > 0.0
            && self.linear_intensity.is_finite()
            && self.linear_intensity > 0.0
            && self.diameter_px.is_finite()
            && self.diameter_px > 0.0
    }
}

/// Visual mapping for synthetic stars. Magnitudes affect linear intensity; BP-RP selects a
/// presentation tint and is not interpreted as an effective temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct SyntheticStarPointMapping {
    pub(in crate::presentation) reference_magnitude_g: f64,
    pub(in crate::presentation) intensity_at_reference: f32,
    pub(in crate::presentation) maximum_intensity: f32,
    pub(in crate::presentation) diameter_px: f32,
}

impl SyntheticStarPointMapping {
    pub(in crate::presentation) const PROTOTYPE: Self = Self {
        reference_magnitude_g: 10.0,
        intensity_at_reference: 20.0,
        maximum_intensity: 800.0,
        diameter_px: 1.0,
    };

    fn is_valid(self) -> bool {
        self.reference_magnitude_g.is_finite()
            && self.intensity_at_reference.is_finite()
            && self.intensity_at_reference > 0.0
            && self.maximum_intensity.is_finite()
            && self.maximum_intensity > 0.0
            && self.diameter_px.is_finite()
            && self.diameter_px > 0.0
    }
}

/// Convert fitted Gaia photometry to a render input after the caller maps its physical position
/// into renderer world coordinates. The color curve is a presentation approximation.
pub(in crate::presentation) fn synthetic_star_point_input(
    star: SyntheticBackgroundStar,
    world_position: Vec3,
    mapping: SyntheticStarPointMapping,
) -> Option<PointSourceRenderInput> {
    let intensity = synthetic_star_linear_intensity(star.apparent_magnitude_g, mapping)?;
    if !star.bp_rp_color_index.is_finite() || !(-1.0..=6.0).contains(&star.bp_rp_color_index) {
        return None;
    }

    let color_srgb = bp_rp_presentation_color_srgb(star.bp_rp_color_index as f32);
    let color_linear = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]).to_linear();
    PointSourceRenderInput::new(
        PointSourceIdentity::SyntheticBackgroundStar(star.id),
        world_position,
        Vec3::new(color_linear.red, color_linear.green, color_linear.blue),
        intensity,
        mapping.diameter_px,
    )
}

/// Map Gaia G magnitude to the same bounded linear intensity used by the point renderer.
pub(in crate::presentation) fn synthetic_star_linear_intensity(
    apparent_magnitude_g: f64,
    mapping: SyntheticStarPointMapping,
) -> Option<f32> {
    if !(5.0..=20.7).contains(&apparent_magnitude_g) {
        return None;
    }
    point_source_linear_intensity(apparent_magnitude_g, mapping)
}

/// Convert an astronomical fixture's apparent Gaia G magnitude and BP-RP color through the
/// same mapping used by generated stars while keeping fixture identity distinct.
pub(in crate::presentation) fn fixture_star_point_input(
    fixture_id: StarfieldFixtureId,
    world_position: Vec3,
    apparent_magnitude_g: f64,
    bp_rp_color_index: f64,
    mapping: SyntheticStarPointMapping,
) -> Option<PointSourceRenderInput> {
    let intensity = point_source_linear_intensity(apparent_magnitude_g, mapping)?;
    if !bp_rp_color_index.is_finite() || !(-1.0..=6.0).contains(&bp_rp_color_index) {
        return None;
    }
    let color_srgb = bp_rp_presentation_color_srgb(bp_rp_color_index as f32);
    let color_linear = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]).to_linear();
    PointSourceRenderInput::new(
        PointSourceIdentity::StarfieldFixture(fixture_id),
        world_position,
        Vec3::new(color_linear.red, color_linear.green, color_linear.blue),
        intensity,
        mapping.diameter_px,
    )
}

fn point_source_linear_intensity(
    apparent_magnitude_g: f64,
    mapping: SyntheticStarPointMapping,
) -> Option<f32> {
    if !mapping.is_valid() || !apparent_magnitude_g.is_finite() {
        return None;
    }
    let magnitude_delta = apparent_magnitude_g - mapping.reference_magnitude_g;
    let flux_ratio = 10.0_f64.powf(-0.4 * magnitude_delta);
    let intensity = (f64::from(mapping.intensity_at_reference) * flux_ratio)
        .min(f64::from(mapping.maximum_intensity)) as f32;
    (intensity.is_finite() && intensity > 0.0).then_some(intensity)
}

/// Adapter contract for the later aggregate-emittance calculation for a real generated system.
pub(in crate::presentation) fn actual_system_point_input(
    system_id: SystemId,
    world_position: Vec3,
    aggregate_linear_color: Vec3,
    aggregate_intensity: f32,
    diameter_px: f32,
) -> Option<PointSourceRenderInput> {
    PointSourceRenderInput::new(
        PointSourceIdentity::ActualSystem(system_id),
        world_position,
        aggregate_linear_color,
        aggregate_intensity,
        diameter_px,
    )
}

fn bp_rp_presentation_color_srgb(bp_rp: f32) -> [f32; 3] {
    const COLOR_ANCHORS: [(f32, [f32; 3]); 8] = [
        (-1.0, [0.56, 0.68, 1.0]),
        (-0.25, [0.72, 0.80, 1.0]),
        (0.5, [0.94, 0.94, 1.0]),
        (1.0, [1.0, 0.88, 0.72]),
        (1.75, [1.0, 0.69, 0.48]),
        (2.75, [1.0, 0.50, 0.31]),
        (4.0, [0.86, 0.31, 0.20]),
        (6.0, [0.63, 0.16, 0.12]),
    ];
    for pair in COLOR_ANCHORS.windows(2) {
        let (left_bp_rp, left_color) = pair[0];
        let (right_bp_rp, right_color) = pair[1];
        if bp_rp <= right_bp_rp {
            let amount = (bp_rp - left_bp_rp) / (right_bp_rp - left_bp_rp);
            return std::array::from_fn(|channel| {
                left_color[channel] + (right_color[channel] - left_color[channel]) * amount
            });
        }
    }
    COLOR_ANCHORS[COLOR_ANCHORS.len() - 1].1
}
