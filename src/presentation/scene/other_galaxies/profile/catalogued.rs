use super::{
    GalaxyAppearance,
    gas::{GasRegion, gas_emission, gas_region},
};
use crate::presentation::scene::STARFIELD_FIXTURE_EDGE_FADE_START;
use bevy::prelude::{Vec2, Vec3};

const M81_GAS: [GasRegion; 4] = [
    gas_region((-0.48, 0.17), (0.25, 0.19, 0.075, 0.11), (0.82, 0.43, 0.47)),
    gas_region(
        (-0.08, -0.37),
        (-0.55, 0.18, 0.065, 0.10),
        (0.55, 0.68, 0.92),
    ),
    gas_region((0.39, 0.20), (0.8, 0.19, 0.070, 0.12), (0.89, 0.47, 0.36)),
    gas_region((0.43, -0.27), (-0.4, 0.16, 0.060, 0.09), (0.54, 0.65, 0.87)),
];

const M101_GAS: [GasRegion; 6] = [
    gas_region((0.22, 0.22), (0.6, 0.16, 0.065, 0.10), (0.91, 0.47, 0.39)),
    gas_region((0.55, 0.11), (-0.4, 0.18, 0.070, 0.11), (0.57, 0.68, 0.94)),
    gas_region((0.18, -0.39), (0.2, 0.18, 0.070, 0.09), (0.83, 0.45, 0.59)),
    gas_region((-0.42, -0.32), (0.7, 0.20, 0.065, 0.11), (0.53, 0.66, 0.90)),
    gas_region((-0.58, 0.16), (-0.3, 0.17, 0.060, 0.08), (0.90, 0.45, 0.35)),
    gas_region((-0.16, 0.48), (0.1, 0.17, 0.065, 0.09), (0.61, 0.67, 0.91)),
];

const M51_GAS: [GasRegion; 5] = [
    gas_region((0.27, 0.17), (-0.3, 0.14, 0.055, 0.12), (0.95, 0.40, 0.32)),
    gas_region((0.48, -0.12), (0.9, 0.16, 0.060, 0.11), (0.58, 0.68, 0.98)),
    gas_region(
        (-0.18, -0.35),
        (-0.2, 0.16, 0.055, 0.10),
        (0.88, 0.43, 0.55),
    ),
    gas_region((-0.52, 0.10), (0.6, 0.15, 0.055, 0.09), (0.59, 0.68, 0.96)),
    gas_region((-0.16, 0.49), (0.1, 0.13, 0.050, 0.08), (0.91, 0.47, 0.36)),
];

pub(super) fn catalogued_emission(point: Vec2, appearance: GalaxyAppearance) -> Vec3 {
    match appearance {
        GalaxyAppearance::M81Spiral => m81_emission(point),
        GalaxyAppearance::M101FaceOn => m101_emission(point),
        GalaxyAppearance::M51Whirlpool => m51_emission(point),
        GalaxyAppearance::M51Companion => m51_companion_emission(point),
        GalaxyAppearance::NGC253EdgeOn => ngc253_emission(point),
        _ => Vec3::ZERO,
    }
}

fn m81_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let fade = 1.0 - smoothstep(0.68, 1.0, radius);
    let texture = mottling(point, 5.0, 7.0);
    let phase = spiral_phase(point, 1.25, 0.2);
    let arms = spiral_ridge(phase, 2.0, 3.2);
    let dust = (0.5 + 0.5 * (2.0 * phase + 1.1).cos()).powf(5.0);
    let bulge = 0.72 * (-(radius / 0.23).powi(2)).exp();
    let disk = 0.13 * (-1.9 * radius).exp() * fade * texture * (1.0 - 0.14 * dust);
    let arm_light = 0.075 * (-1.7 * radius).exp() * fade * arms;

    Vec3::new(1.0, 0.85, 0.69) * bulge
        + Vec3::new(0.62, 0.66, 0.72) * disk
        + Vec3::new(0.49, 0.61, 0.85) * arm_light
        + gas_emission(point, &M81_GAS)
}

fn m101_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let angle = point.y.atan2(point.x);
    let fade = 1.0 - smoothstep(0.56, 1.0, radius);
    let texture = mottling(point, 4.2, 6.3);
    let asymmetry = 0.76 + 0.18 * (angle - 0.7).cos() + 0.08 * (3.0 * angle + 0.2).sin();
    let phase = spiral_phase(point, 1.05, -0.45);
    let arms = spiral_ridge(phase, 3.0, 2.4);
    let bulge = 0.31 * (-(radius / 0.17).powi(2)).exp();
    let disk = 0.095 * (-1.45 * radius).exp() * fade * texture * asymmetry;
    let arm_light = 0.095 * (-1.25 * radius).exp() * fade * arms * asymmetry;

    Vec3::new(1.0, 0.84, 0.69) * bulge
        + Vec3::new(0.59, 0.66, 0.76) * disk
        + Vec3::new(0.48, 0.62, 0.89) * arm_light
        + gas_emission(point, &M101_GAS)
}

fn m51_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let fade = 1.0 - smoothstep(0.64, 1.0, radius);
    let texture = mottling(point, 5.7, 8.2);
    let phase = spiral_phase(point, 1.55, 0.5);
    let arms = spiral_ridge(phase, 2.0, 4.0);
    let dust = (0.5 + 0.5 * (2.0 * phase - 0.6).cos()).powf(6.0);
    let bulge = 0.60 * (-(radius / 0.19).powi(2)).exp();
    let disk = 0.12 * (-1.8 * radius).exp() * fade * texture * (1.0 - 0.18 * dust);
    let arm_light = 0.13 * (-1.55 * radius).exp() * fade * arms;

    Vec3::new(1.0, 0.84, 0.67) * bulge
        + Vec3::new(0.58, 0.66, 0.78) * disk
        + Vec3::new(0.50, 0.64, 0.94) * arm_light
        + gas_emission(point, &M51_GAS)
}

fn m51_companion_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let texture = mottling(point, 4.0, 6.0);
    let core = 0.66 * (-(radius / 0.27).powi(2)).exp();
    let halo = 0.15
        * (-1.55 * radius).exp()
        * (1.0 - smoothstep(STARFIELD_FIXTURE_EDGE_FADE_START, 1.0, radius))
        * texture;
    let tidal_warmth = gaussian_glow(point, Vec2::new(-0.25, 0.12), 0.55, 0.24, 0.07, 0.18);

    Vec3::new(1.0, 0.82, 0.64) * core
        + Vec3::new(0.69, 0.66, 0.63) * halo
        + Vec3::new(0.91, 0.58, 0.42) * tidal_warmth
}

fn ngc253_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let fade = 1.0 - smoothstep(0.55, 1.0, radius);
    let dust_lane =
        (-(point.y / 0.055).powi(2)).exp() * (1.0 - smoothstep(0.64, 0.96, point.x.abs()));
    let disk = 0.18 * (-1.6 * radius).exp() * fade * mottling(point, 5.0, 7.5);
    let disk = disk * (1.0 - 0.30 * dust_lane);
    let bulge = 0.64 * (-(radius / 0.20).powi(2)).exp();
    // A restrained visible-light proxy for the broad starburst wind, not its unresolved jets.
    let wind = gaussian_glow(point, Vec2::new(0.0, 0.23), 0.25, 0.15, 0.045, 0.0)
        + gaussian_glow(point, Vec2::new(0.0, -0.23), 0.25, 0.15, 0.045, 0.0);

    Vec3::new(0.96, 0.79, 0.63) * bulge
        + Vec3::new(0.59, 0.65, 0.72) * disk
        + Vec3::new(0.86, 0.42, 0.32) * wind
}

fn mottling(point: Vec2, broad_frequency: f32, fine_frequency: f32) -> f32 {
    let broad = (broad_frequency * point.x + 2.4 * point.y).sin()
        * (broad_frequency * 0.82 * point.y - 1.3 * point.x).cos();
    let fine = (fine_frequency * point.x - 0.7 * point.y).sin()
        * (fine_frequency * 0.76 * point.y + 1.8 * point.x).cos();
    (1.0 + 0.13 * broad + 0.055 * fine).clamp(0.68, 1.24)
}

fn spiral_phase(point: Vec2, winding: f32, offset: f32) -> f32 {
    point.y.atan2(point.x) + winding * point.length().max(0.08).ln() + offset
}

fn spiral_ridge(phase: f32, arm_count: f32, sharpness: f32) -> f32 {
    (0.5 + 0.5 * (arm_count * phase).cos()).powf(sharpness)
}

fn gaussian_glow(
    point: Vec2,
    center: Vec2,
    length: f32,
    width: f32,
    strength: f32,
    angle: f32,
) -> f32 {
    let delta = point - center;
    let (sin_angle, cos_angle) = angle.sin_cos();
    let along = delta.x * cos_angle + delta.y * sin_angle;
    let across = -delta.x * sin_angle + delta.y * cos_angle;
    strength * (-0.5 * ((along / length).powi(2) + (across / width).powi(2))).exp()
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
