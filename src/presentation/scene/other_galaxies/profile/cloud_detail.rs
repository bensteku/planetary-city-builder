use super::gas::{GasRegion, gas_emission, gas_region};
use bevy::prelude::{Vec2, Vec3};

#[derive(Clone, Copy)]
struct Filament {
    center: Vec2,
    angle: f32,
    length: f32,
    width: f32,
    bend: f32,
    strength: f32,
    waves: f32,
    phase: f32,
    color: Vec3,
}

const fn filament(
    center: (f32, f32),
    shape: (f32, f32, f32, f32, f32, f32, f32),
    color: (f32, f32, f32),
) -> Filament {
    Filament {
        center: Vec2::new(center.0, center.1),
        angle: shape.0,
        length: shape.1,
        width: shape.2,
        bend: shape.3,
        strength: shape.4,
        waves: shape.5,
        phase: shape.6,
        color: Vec3::new(color.0, color.1, color.2),
    }
}

#[derive(Clone, Copy)]
struct StellarKnot {
    center: Vec2,
    radius: f32,
    strength: f32,
    color: Vec3,
}

const fn stellar_knot(
    center: (f32, f32),
    radius: f32,
    strength: f32,
    color: (f32, f32, f32),
) -> StellarKnot {
    StellarKnot {
        center: Vec2::new(center.0, center.1),
        radius,
        strength,
        color: Vec3::new(color.0, color.1, color.2),
    }
}

const LMC_GAS: [GasRegion; 18] = [
    gas_region((0.47, 0.10), (0.15, 0.12, 0.050, 0.48), (1.00, 0.24, 0.14)),
    gas_region((0.48, 0.12), (-0.20, 0.10, 0.045, 0.32), (1.00, 0.44, 0.31)),
    gas_region((0.40, 0.17), (0.80, 0.10, 0.035, 0.25), (0.70, 0.54, 0.96)),
    gas_region(
        (0.31, -0.12),
        (-0.30, 0.12, 0.055, 0.22),
        (0.92, 0.30, 0.20),
    ),
    gas_region((0.10, 0.30), (0.50, 0.15, 0.060, 0.20), (0.80, 0.42, 0.63)),
    gas_region(
        (-0.19, 0.34),
        (-0.40, 0.13, 0.060, 0.17),
        (0.40, 0.62, 0.96),
    ),
    gas_region((-0.44, 0.14), (0.30, 0.15, 0.070, 0.22), (0.96, 0.32, 0.21)),
    gas_region(
        (-0.64, -0.08),
        (-0.20, 0.12, 0.055, 0.17),
        (0.52, 0.65, 0.92),
    ),
    gas_region(
        (-0.28, -0.34),
        (0.40, 0.14, 0.060, 0.19),
        (0.82, 0.36, 0.51),
    ),
    gas_region(
        (0.08, -0.38),
        (-0.40, 0.16, 0.060, 0.16),
        (0.46, 0.64, 0.96),
    ),
    gas_region((0.47, -0.29), (0.20, 0.14, 0.055, 0.24), (0.96, 0.30, 0.18)),
    gas_region((0.72, 0.29), (0.70, 0.12, 0.045, 0.16), (0.55, 0.68, 0.98)),
    gas_region((-0.70, 0.38), (0.25, 0.10, 0.045, 0.14), (0.90, 0.38, 0.31)),
    gas_region(
        (-0.53, -0.45),
        (-0.40, 0.12, 0.050, 0.16),
        (0.48, 0.65, 0.94),
    ),
    gas_region((-0.02, 0.54), (0.80, 0.11, 0.045, 0.13), (0.96, 0.36, 0.32)),
    gas_region((0.25, 0.51), (-0.50, 0.13, 0.050, 0.16), (0.50, 0.66, 0.96)),
    gas_region((0.65, -0.42), (0.30, 0.12, 0.050, 0.18), (0.94, 0.34, 0.28)),
    gas_region((0.02, -0.60), (0.10, 0.11, 0.045, 0.12), (0.65, 0.66, 0.94)),
];

const SMC_GAS: [GasRegion; 14] = [
    gas_region((-0.35, 0.05), (0.20, 0.15, 0.060, 0.23), (0.92, 0.35, 0.24)),
    gas_region(
        (-0.10, 0.24),
        (-0.30, 0.12, 0.055, 0.19),
        (0.48, 0.65, 0.97),
    ),
    gas_region((0.15, -0.18), (0.50, 0.16, 0.065, 0.22), (0.82, 0.37, 0.59)),
    gas_region((0.43, 0.20), (0.40, 0.16, 0.065, 0.25), (0.95, 0.30, 0.19)),
    gas_region(
        (0.62, -0.04),
        (-0.20, 0.13, 0.055, 0.16),
        (0.44, 0.62, 0.95),
    ),
    gas_region(
        (-0.62, -0.12),
        (0.20, 0.12, 0.060, 0.15),
        (0.92, 0.38, 0.30),
    ),
    gas_region(
        (-0.53, 0.40),
        (-0.40, 0.11, 0.050, 0.16),
        (0.48, 0.64, 0.97),
    ),
    gas_region(
        (-0.20, -0.43),
        (0.70, 0.14, 0.055, 0.19),
        (0.94, 0.36, 0.27),
    ),
    gas_region((0.22, 0.45), (-0.10, 0.13, 0.055, 0.16), (0.54, 0.67, 0.98)),
    gas_region((0.70, 0.30), (0.40, 0.12, 0.050, 0.17), (0.95, 0.39, 0.31)),
    gas_region(
        (0.72, -0.35),
        (-0.50, 0.12, 0.055, 0.15),
        (0.48, 0.63, 0.95),
    ),
    gas_region((-0.76, 0.12), (0.30, 0.11, 0.050, 0.13), (0.90, 0.38, 0.34)),
    gas_region((0.05, 0.62), (-0.30, 0.12, 0.055, 0.16), (0.52, 0.65, 0.94)),
    gas_region((0.44, -0.55), (0.30, 0.12, 0.050, 0.15), (0.92, 0.36, 0.26)),
];

const LMC_FILAMENTS: [Filament; 9] = [
    filament(
        (0.39, 0.12),
        (0.2, 0.35, 0.014, 0.04, 0.13, 18.0, 0.4),
        (0.98, 0.30, 0.21),
    ),
    filament(
        (0.48, 0.09),
        (1.1, 0.27, 0.012, -0.03, 0.14, 22.0, 1.7),
        (0.92, 0.41, 0.32),
    ),
    filament(
        (0.30, 0.21),
        (-0.6, 0.30, 0.015, 0.05, 0.11, 16.0, 0.7),
        (0.67, 0.61, 0.97),
    ),
    filament(
        (0.03, 0.33),
        (-0.2, 0.46, 0.018, 0.03, 0.10, 14.0, 1.1),
        (0.89, 0.36, 0.32),
    ),
    filament(
        (-0.23, 0.28),
        (0.9, 0.38, 0.015, -0.04, 0.10, 20.0, 0.8),
        (0.53, 0.66, 0.97),
    ),
    filament(
        (-0.44, 0.05),
        (-0.8, 0.40, 0.018, 0.02, 0.11, 15.0, 0.2),
        (0.92, 0.43, 0.33),
    ),
    filament(
        (-0.48, -0.24),
        (0.4, 0.37, 0.014, 0.06, 0.09, 19.0, 2.4),
        (0.59, 0.66, 0.98),
    ),
    filament(
        (-0.15, -0.35),
        (1.0, 0.43, 0.016, -0.05, 0.10, 17.0, 1.3),
        (0.92, 0.38, 0.31),
    ),
    filament(
        (0.17, -0.38),
        (-0.3, 0.42, 0.018, 0.05, 0.10, 15.0, 0.6),
        (0.54, 0.66, 0.97),
    ),
];

const SMC_FILAMENTS: [Filament; 8] = [
    filament(
        (-0.49, 0.07),
        (0.2, 0.39, 0.018, 0.06, 0.12, 16.0, 0.3),
        (0.96, 0.38, 0.28),
    ),
    filament(
        (-0.35, 0.20),
        (-0.7, 0.31, 0.016, -0.02, 0.11, 19.0, 1.5),
        (0.55, 0.67, 0.98),
    ),
    filament(
        (-0.13, 0.05),
        (0.8, 0.34, 0.015, 0.05, 0.10, 17.0, 2.1),
        (0.93, 0.40, 0.33),
    ),
    filament(
        (-0.25, -0.20),
        (-0.4, 0.39, 0.018, 0.03, 0.11, 15.0, 0.8),
        (0.50, 0.64, 0.96),
    ),
    filament(
        (0.01, -0.18),
        (0.1, 0.44, 0.014, -0.05, 0.12, 20.0, 1.2),
        (0.94, 0.36, 0.27),
    ),
    filament(
        (0.20, -0.05),
        (0.8, 0.42, 0.017, 0.04, 0.11, 14.0, 0.2),
        (0.56, 0.67, 0.98),
    ),
    filament(
        (0.36, 0.18),
        (-0.6, 0.37, 0.015, -0.03, 0.13, 18.0, 2.3),
        (0.95, 0.39, 0.28),
    ),
    filament(
        (0.49, 0.37),
        (0.4, 0.34, 0.014, 0.05, 0.09, 16.0, 1.8),
        (0.52, 0.66, 0.96),
    ),
];

const LMC_KNOTS: [StellarKnot; 8] = [
    stellar_knot((0.49, 0.10), 0.025, 0.30, (0.72, 0.82, 1.00)),
    stellar_knot((0.26, 0.22), 0.020, 0.16, (0.68, 0.80, 1.00)),
    stellar_knot((-0.12, 0.40), 0.023, 0.14, (0.92, 0.78, 0.63)),
    stellar_knot((-0.44, 0.14), 0.020, 0.15, (0.69, 0.80, 1.00)),
    stellar_knot((-0.53, -0.27), 0.026, 0.17, (0.96, 0.78, 0.58)),
    stellar_knot((-0.12, -0.43), 0.019, 0.13, (0.69, 0.82, 1.00)),
    stellar_knot((0.28, -0.36), 0.025, 0.16, (0.92, 0.75, 0.62)),
    stellar_knot((0.67, -0.12), 0.020, 0.14, (0.68, 0.81, 1.00)),
];

const SMC_KNOTS: [StellarKnot; 6] = [
    stellar_knot((-0.44, 0.08), 0.024, 0.18, (0.95, 0.77, 0.61)),
    stellar_knot((-0.27, 0.29), 0.019, 0.13, (0.67, 0.81, 1.00)),
    stellar_knot((-0.08, 0.04), 0.021, 0.14, (0.96, 0.78, 0.64)),
    stellar_knot((0.18, -0.18), 0.023, 0.16, (0.67, 0.80, 1.00)),
    stellar_knot((0.44, 0.20), 0.022, 0.17, (0.97, 0.78, 0.61)),
    stellar_knot((0.65, -0.06), 0.018, 0.12, (0.68, 0.81, 1.00)),
];

pub(super) fn large_magellanic_emission(point: Vec2) -> Vec3 {
    let turbulence = cloud_turbulence(point, 0.37);
    let dust = dust_absorption(point, 0.72);
    let diffuse = 0.07 * (0.65 + 0.45 * turbulence).max(0.16) * dust;
    let warm_haze = 0.03 * smooth_blob(point, Vec2::new(-0.12, 0.04), 0.68, 0.35);
    Vec3::new(0.54, 0.61, 0.75) * diffuse
        + Vec3::new(0.70, 0.48, 0.39) * warm_haze
        + gas_emission(point, &LMC_GAS) * 0.50
        + filament_emission(point, &LMC_FILAMENTS) * 0.34
        + knot_emission(point, &LMC_KNOTS) * 0.55
        + bubble_shell(point, Vec2::new(0.20, 0.19), 0.21, 0.018, 0.07, 0.91, 0.16)
}

pub(super) fn small_magellanic_emission(point: Vec2) -> Vec3 {
    let turbulence = cloud_turbulence(point, 1.91);
    let dust = dust_absorption(point, 2.14);
    let diffuse = 0.06 * (0.60 + 0.48 * turbulence).max(0.12) * dust;
    let wing_haze = 0.04 * smooth_blob(point, Vec2::new(0.46, 0.20), 0.34, 0.18);
    Vec3::new(0.52, 0.63, 0.78) * diffuse
        + Vec3::new(0.48, 0.62, 0.82) * wing_haze
        + gas_emission(point, &SMC_GAS) * 0.50
        + filament_emission(point, &SMC_FILAMENTS) * 0.34
        + knot_emission(point, &SMC_KNOTS) * 0.55
        + bubble_shell(
            point,
            Vec2::new(-0.21, 0.12),
            0.18,
            0.015,
            -0.25,
            0.54,
            0.12,
        )
}

fn filament_emission(point: Vec2, filaments: &[Filament]) -> Vec3 {
    filaments
        .iter()
        .copied()
        .fold(Vec3::ZERO, |emission, filament| {
            let delta = point - filament.center;
            let (sin_angle, cos_angle) = filament.angle.sin_cos();
            let along = delta.x * cos_angle + delta.y * sin_angle;
            let across = -delta.x * sin_angle + delta.y * cos_angle;
            let normalized_along = along / filament.length;
            if normalized_along.abs() >= 1.0 {
                return emission;
            }
            let bend = filament.bend * normalized_along * normalized_along;
            let ripple = 0.06 * filament.width * (filament.waves * along + filament.phase).sin();
            let width_modulation =
                0.88 + 0.12 * (2.1 * filament.waves * along + filament.phase).cos().abs();
            let distance = (across - bend - ripple) / (filament.width * width_modulation);
            let end_fade = 1.0 - smoothstep(0.68, 1.0, normalized_along.abs());
            let brokenness = 0.75
                + 0.25
                    * (0.5
                        + 0.5
                            * (9.3 * along + filament.phase).sin()
                            * (6.7 * along - filament.phase).cos());
            emission
                + filament.color
                    * (filament.strength
                        * (-0.5 * distance * distance).exp()
                        * end_fade
                        * brokenness)
        })
}

fn knot_emission(point: Vec2, knots: &[StellarKnot]) -> Vec3 {
    knots.iter().copied().fold(Vec3::ZERO, |emission, knot| {
        let distance_squared = (point - knot.center).length_squared() / knot.radius.powi(2);
        emission + knot.color * (knot.strength * (-0.5 * distance_squared).exp())
    })
}

fn bubble_shell(
    point: Vec2,
    center: Vec2,
    radius: f32,
    width: f32,
    angle: f32,
    arc_width: f32,
    strength: f32,
) -> Vec3 {
    let delta = point - center;
    let radial_distance = delta.length();
    let direction = delta.y.atan2(delta.x);
    let angular_distance = wrap_angle(direction - angle);
    let arc = (-0.5 * (angular_distance / arc_width).powi(2)).exp();
    let shell = (-0.5 * ((radial_distance - radius) / width).powi(2)).exp();
    let broken_shell = (0.65 + 0.35 * (5.0 * direction + 0.6).sin().max(0.0)) * arc;
    Vec3::new(0.92, 0.36, 0.28) * (strength * shell * broken_shell)
}

fn smooth_blob(point: Vec2, center: Vec2, radius_x: f32, radius_y: f32) -> f32 {
    let delta = point - center;
    (-0.5 * ((delta.x / radius_x).powi(2) + (delta.y / radius_y).powi(2))).exp()
}

fn cloud_turbulence(point: Vec2, phase: f32) -> f32 {
    let broad = (4.7 * point.x + 2.2 * point.y + phase).sin()
        * (3.4 * point.y - 1.8 * point.x - phase).cos();
    let middle = (10.3 * point.x - 4.1 * point.y + phase * 1.7).sin()
        * (8.2 * point.y + 3.7 * point.x + phase).cos();
    let fine = (21.0 * point.x + 6.2 * point.y - phase).sin()
        * (18.0 * point.y - 8.6 * point.x + phase * 0.8).cos();
    (0.52 + 0.20 * broad + 0.08 * middle + 0.035 * fine).clamp(0.12, 0.92)
}

fn dust_absorption(point: Vec2, phase: f32) -> f32 {
    let lane_a = (6.0 * point.y + 2.1 * point.x + phase).sin();
    let lane_b = (9.7 * point.y - 3.5 * point.x - phase).sin();
    let lane_c = (14.0 * point.x + 5.2 * point.y + phase * 0.6).sin();
    let dark_filament = (lane_a * lane_b * lane_c).max(0.0).powi(3);
    (1.0 - 0.22 * dark_filament).clamp(0.65, 1.0)
}

fn wrap_angle(angle: f32) -> f32 {
    angle.sin().atan2(angle.cos())
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
