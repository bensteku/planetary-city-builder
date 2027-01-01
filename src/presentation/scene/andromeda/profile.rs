use crate::presentation::scene::STARFIELD_FIXTURE_EDGE_FADE_START;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

const RADIAL_RINGS: usize = 48;
const ANGULAR_SEGMENTS: usize = 192;

#[derive(Clone, Copy)]
struct GasRegion {
    center_x: f32,
    center_y: f32,
    angle: f32,
    length: f32,
    width: f32,
    strength: f32,
    color: Vec3,
}

// Diffuse star-forming regions follow the broad arms but remain soft at M31's apparent scale.
const GAS_REGIONS: [GasRegion; 8] = [
    GasRegion {
        center_x: -0.67,
        center_y: -0.08,
        angle: 0.20,
        length: 0.12,
        width: 0.045,
        strength: 0.19,
        color: Vec3::new(0.95, 0.28, 0.20),
    },
    GasRegion {
        center_x: -0.48,
        center_y: 0.16,
        angle: 0.36,
        length: 0.11,
        width: 0.05,
        strength: 0.16,
        color: Vec3::new(0.78, 0.31, 0.45),
    },
    GasRegion {
        center_x: -0.25,
        center_y: -0.27,
        angle: -0.48,
        length: 0.15,
        width: 0.05,
        strength: 0.17,
        color: Vec3::new(0.42, 0.60, 0.91),
    },
    GasRegion {
        center_x: 0.02,
        center_y: 0.31,
        angle: 0.18,
        length: 0.12,
        width: 0.045,
        strength: 0.15,
        color: Vec3::new(0.96, 0.37, 0.25),
    },
    GasRegion {
        center_x: 0.27,
        center_y: -0.20,
        angle: -0.55,
        length: 0.14,
        width: 0.05,
        strength: 0.18,
        color: Vec3::new(0.62, 0.42, 0.75),
    },
    GasRegion {
        center_x: 0.45,
        center_y: 0.11,
        angle: 0.35,
        length: 0.12,
        width: 0.045,
        strength: 0.21,
        color: Vec3::new(0.98, 0.30, 0.19),
    },
    GasRegion {
        center_x: 0.64,
        center_y: -0.05,
        angle: -0.22,
        length: 0.10,
        width: 0.04,
        strength: 0.14,
        color: Vec3::new(0.44, 0.65, 0.96),
    },
    GasRegion {
        center_x: 0.72,
        center_y: 0.13,
        angle: 0.30,
        length: 0.08,
        width: 0.035,
        strength: 0.12,
        color: Vec3::new(0.91, 0.35, 0.25),
    },
];

pub(super) fn andromeda_profile_mesh() -> Mesh {
    let vertex_count = 1 + RADIAL_RINGS * ANGULAR_SEGMENTS;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut colors = Vec::with_capacity(vertex_count);

    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);
    colors.push(surface_emission(Vec2::ZERO).extend(1.0).to_array());
    for ring in 1..=RADIAL_RINGS {
        let radius = ring as f32 / RADIAL_RINGS as f32;
        for segment in 0..ANGULAR_SEGMENTS {
            let angle = std::f32::consts::TAU * segment as f32 / ANGULAR_SEGMENTS as f32;
            let point = deformed_disk_point(radius, angle);
            positions.push(point.extend(0.0).to_array());
            normals.push([0.0, 0.0, 1.0]);
            uvs.push((point * 0.5 + Vec2::splat(0.5)).to_array());
            let edge_variation = 0.18 * (outer_edge_radius(angle) - 1.0);
            let opacity = 1.0
                - smootherstep(
                    STARFIELD_FIXTURE_EDGE_FADE_START + edge_variation,
                    1.0,
                    radius,
                );
            colors.push(
                (surface_emission(point) * opacity)
                    .extend(opacity)
                    .to_array(),
            );
        }
    }

    let mut indices = Vec::with_capacity(RADIAL_RINGS * ANGULAR_SEGMENTS * 6);
    for segment in 0..ANGULAR_SEGMENTS {
        let next = (segment + 1) % ANGULAR_SEGMENTS;
        indices.extend([1 + segment as u32, 1 + next as u32, 0]);
    }
    for ring in 1..RADIAL_RINGS {
        let inner = 1 + (ring - 1) * ANGULAR_SEGMENTS;
        let outer = inner + ANGULAR_SEGMENTS;
        for segment in 0..ANGULAR_SEGMENTS {
            let next = (segment + 1) % ANGULAR_SEGMENTS;
            let inner_here = (inner + segment) as u32;
            let inner_next = (inner + next) as u32;
            let outer_here = (outer + segment) as u32;
            let outer_next = (outer + next) as u32;
            indices.extend([
                inner_here, outer_here, inner_next, inner_next, outer_here, outer_next,
            ]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn deformed_disk_point(radius: f32, angle: f32) -> Vec2 {
    let outer_weight = smoothstep(0.2, 1.0, radius);
    let edge_variation = outer_edge_radius(angle) - 1.0;
    let radius_scale = 1.0 + outer_weight * edge_variation;
    let twisted_angle = angle + 0.035 * outer_weight * radius * (2.0 * angle + 0.4).sin();
    let vertical_warp = 0.035 * outer_weight * radius * (2.0 * angle - 0.8).sin();
    Vec2::new(
        radius * radius_scale * twisted_angle.cos(),
        radius * radius_scale * twisted_angle.sin() + vertical_warp,
    )
}

fn outer_edge_radius(angle: f32) -> f32 {
    1.0 + 0.052 * (3.0 * angle + 0.5).sin()
        + 0.038 * (5.0 * angle - 1.1).cos()
        + 0.022 * (8.0 * angle + 0.3).sin()
        + 0.014 * (13.0 * angle - 1.6).cos()
}

fn surface_emission(point: Vec2) -> Vec3 {
    let radius = point.length();
    let angle = point.y.atan2(point.x);
    let normalized_radius = radius / outer_edge_radius(angle).max(0.75);
    let edge_fade = 1.0 - smoothstep(STARFIELD_FIXTURE_EDGE_FADE_START, 1.0, normalized_radius);
    let bulge = 1.2 * (-(radius / 0.22).powi(2)).exp();
    let disk = 0.14 * (-2.1 * normalized_radius).exp() * edge_fade;

    let spiral_phase = angle + 1.65 * normalized_radius.max(0.08).ln() + 0.3;
    let arm_ridge = (0.5 + 0.5 * (2.0 * spiral_phase).cos()).powf(4.0);
    let dust_gap = (0.5 + 0.5 * (2.0 * spiral_phase + 0.9).cos()).powf(7.0);
    let broad_clouds =
        (7.2 * point.x + 3.1 * point.y + 0.4).sin() * (6.6 * point.y - 1.3 * point.x).cos();
    let smaller_clouds =
        (13.0 * point.x - 4.0 * point.y + 1.2).sin() * (10.0 * point.y + 2.5 * point.x - 0.7).cos();
    let mottling = (1.0 + 0.20 * broad_clouds + 0.10 * smaller_clouds).clamp(0.48, 1.38);
    let disk_base = disk * mottling * (1.0 - 0.22 * dust_gap);
    let arm_glow = disk * (0.48 + 0.16 * broad_clouds) * arm_ridge;

    let warm_core = Vec3::new(1.0, 0.84, 0.65) * bulge;
    let muted_disk = Vec3::new(0.58, 0.65, 0.76) * disk_base;
    let spiral_light = Vec3::new(0.48, 0.57, 0.75) * arm_glow;
    warm_core + muted_disk + spiral_light + gas_region_emission(point)
}

fn gas_region_emission(point: Vec2) -> Vec3 {
    GAS_REGIONS
        .iter()
        .copied()
        .fold(Vec3::ZERO, |emission, region| {
            let delta = point - Vec2::new(region.center_x, region.center_y);
            let (sin_angle, cos_angle) = region.angle.sin_cos();
            let along_arm = delta.x * cos_angle + delta.y * sin_angle;
            let across_arm = -delta.x * sin_angle + delta.y * cos_angle;
            let distance_squared =
                (along_arm / region.length).powi(2) + (across_arm / region.width).powi(2);
            let soft_cloud = (-0.5 * distance_squared).exp();
            emission + region.color * (region.strength * soft_cloud)
        })
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smootherstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
