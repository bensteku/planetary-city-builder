use bevy::prelude::{Vec2, Vec3};

#[derive(Clone, Copy)]
pub(super) struct GasRegion {
    pub(super) center: Vec2,
    pub(super) angle: f32,
    pub(super) length: f32,
    pub(super) width: f32,
    pub(super) strength: f32,
    pub(super) color: Vec3,
}

pub(super) const fn gas_region(
    center: (f32, f32),
    shape: (f32, f32, f32, f32),
    color: (f32, f32, f32),
) -> GasRegion {
    GasRegion {
        center: Vec2::new(center.0, center.1),
        angle: shape.0,
        length: shape.1,
        width: shape.2,
        strength: shape.3,
        color: Vec3::new(color.0, color.1, color.2),
    }
}

pub(super) const M33_GAS: [GasRegion; 7] = [
    gas_region((0.36, 0.12), (0.3, 0.12, 0.045, 0.25), (0.95, 0.28, 0.20)),
    gas_region((0.08, 0.34), (0.8, 0.11, 0.04, 0.35), (0.90, 0.32, 0.24)),
    gas_region((-0.24, 0.27), (-0.4, 0.11, 0.045, 0.20), (0.42, 0.60, 0.95)),
    gas_region((-0.47, 0.05), (0.2, 0.14, 0.05, 0.22), (0.78, 0.34, 0.52)),
    gas_region((-0.22, -0.32), (0.2, 0.12, 0.05, 0.20), (0.48, 0.64, 0.98)),
    gas_region((0.20, -0.29), (-0.5, 0.14, 0.05, 0.28), (0.94, 0.30, 0.20)),
    gas_region((0.58, -0.10), (-0.3, 0.11, 0.04, 0.18), (0.68, 0.46, 0.82)),
];

pub(super) fn gas_emission(point: Vec2, regions: &[GasRegion]) -> Vec3 {
    regions
        .iter()
        .copied()
        .fold(Vec3::ZERO, |emission, region| {
            let delta = point - region.center;
            let (sin_angle, cos_angle) = region.angle.sin_cos();
            let along = delta.x * cos_angle + delta.y * sin_angle;
            let across = -delta.x * sin_angle + delta.y * cos_angle;
            let distance_squared =
                (along / region.length).powi(2) + (across / region.width).powi(2);
            emission + region.color * (region.strength * (-0.5 * distance_squared).exp())
        })
}
