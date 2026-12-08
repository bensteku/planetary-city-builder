use bevy::math::Vec3;

use super::minor_body_shape_noise::{hash_unit, value_noise};

const AXIS_SCALE_BASE: f32 = 0.90;
const AXIS_SCALE_VARIANCE: f32 = 0.20;
const NOISE_FREQUENCIES: [f32; 3] = [2.7, 6.3, 13.1];
const NOISE_AMPLITUDES: [f32; 3] = [0.11, 0.045, 0.018];
const RADIAL_BOUNDS: [f32; 2] = [0.80, 1.20];

/// Preserve the original reconstruction path for snapshots carrying generator version 1.
pub(super) fn point(direction: Vec3, seed: u64) -> Vec3 {
    let axis = Vec3::new(
        AXIS_SCALE_BASE + hash_unit(seed ^ 0x17a2_8b31) * AXIS_SCALE_VARIANCE,
        AXIS_SCALE_BASE + hash_unit(seed ^ 0x63d9_4f05) * AXIS_SCALE_VARIANCE,
        AXIS_SCALE_BASE + hash_unit(seed ^ 0xb5c0_2e79) * AXIS_SCALE_VARIANCE,
    );
    let scaled = direction * axis;
    let broad = value_noise(scaled * NOISE_FREQUENCIES[0], seed ^ 0x9e37_79b9_7f4a_7c15);
    let mid = value_noise(scaled * NOISE_FREQUENCIES[1], seed ^ 0xd1b5_4a32_d192_ed03);
    let fine = value_noise(scaled * NOISE_FREQUENCIES[2], seed ^ 0x94d0_49bb_1331_11eb);
    let radius = (1.0
        + NOISE_AMPLITUDES[0] * broad
        + NOISE_AMPLITUDES[1] * mid
        + NOISE_AMPLITUDES[2] * fine)
        .clamp(RADIAL_BOUNDS[0], RADIAL_BOUNDS[1]);
    scaled.normalize_or_zero() * radius
}
