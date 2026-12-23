use bevy::prelude::{UVec4, Vec4};
use bevy::reflect::Reflect;
use bevy::render::render_resource::ShaderType;

use crate::universe::MAX_STARS;

pub(in crate::presentation::scene) const MAX_SPHERE_SHADOWS_PER_STAR: usize = 4;
pub(in crate::presentation::scene) const MAX_RING_SHADOWS_PER_STAR: usize = 2;

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation::scene) struct StellarRingShadowUniform {
    /// Ring center relative to receiver center; W stores inner radius in receiver radii.
    pub(in crate::presentation::scene) center_inner_radius: Vec4,
    /// Ring plane normal; W stores outer radius in receiver radii.
    pub(in crate::presentation::scene) normal_outer_radius: Vec4,
    /// Normal optical depth and the ring inner fraction.
    pub(in crate::presentation::scene) profile: Vec4,
    /// Seed used by the shared radial density profile.
    pub(in crate::presentation::scene) seed: UVec4,
    /// Up to four normalized gap intervals and their residual optical depths.
    pub(in crate::presentation::scene) gaps: [Vec4; 4],
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::presentation::scene) struct StellarShadowUniform {
    /// Receiver center in render-local display coordinates; W stores its radius.
    pub(in crate::presentation::scene) receiver_center_radius: Vec4,
    /// Stellar centers relative to the receiver in receiver radii; W stores stellar radius.
    pub(in crate::presentation::scene) star_offsets: [Vec4; MAX_STARS as usize],
    /// Normalized stellar irradiance weights. W stores source count.
    pub(in crate::presentation::scene) star_weights: Vec4,
    /// Per-star packed spherical blockers, each relative to the receiver.
    pub(in crate::presentation::scene) sphere_blockers:
        [Vec4; MAX_STARS as usize * MAX_SPHERE_SHADOWS_PER_STAR],
    /// Number of leading sphere blockers for each star.
    pub(in crate::presentation::scene) sphere_counts: UVec4,
    /// Per-star packed ring blockers, each relative to the receiver.
    pub(in crate::presentation::scene) ring_blockers:
        [StellarRingShadowUniform; MAX_STARS as usize * MAX_RING_SHADOWS_PER_STAR],
    /// Number of leading ring blockers for each star.
    pub(in crate::presentation::scene) ring_counts: UVec4,
}
