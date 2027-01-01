use super::{
    GalaxyAppearance,
    catalogued::catalogued_emission,
    cloud_detail::{large_magellanic_emission, small_magellanic_emission},
    gas::{M33_GAS, gas_emission},
};
use crate::presentation::scene::STARFIELD_FIXTURE_EDGE_FADE_START;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

pub(in crate::presentation::scene::other_galaxies) fn profile_mesh(
    appearance: GalaxyAppearance,
) -> Mesh {
    let (radial_rings, angular_segments) = mesh_resolution(appearance);
    let vertex_count = 1 + radial_rings * angular_segments;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut colors = Vec::with_capacity(vertex_count);
    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);
    colors.push(
        surface_emission(Vec2::ZERO, appearance)
            .extend(1.0)
            .to_array(),
    );

    for ring in 1..=radial_rings {
        let radius = ring as f32 / radial_rings as f32;
        for segment in 0..angular_segments {
            let angle = std::f32::consts::TAU * segment as f32 / angular_segments as f32;
            let point = deformed_point(radius, angle, appearance);
            positions.push(point.extend(0.0).to_array());
            normals.push([0.0, 0.0, 1.0]);
            uvs.push((point * 0.5 + Vec2::splat(0.5)).to_array());
            let opacity = outer_opacity(radius, angle, appearance);
            colors.push(
                (surface_emission(point, appearance) * opacity)
                    .extend(opacity)
                    .to_array(),
            );
        }
    }

    let mut indices = Vec::with_capacity(radial_rings * angular_segments * 6);
    for segment in 0..angular_segments {
        let next = (segment + 1) % angular_segments;
        indices.extend([1 + segment as u32, 1 + next as u32, 0]);
    }
    for ring in 1..radial_rings {
        let inner = 1 + (ring - 1) * angular_segments;
        let outer = inner + angular_segments;
        for segment in 0..angular_segments {
            let next = (segment + 1) % angular_segments;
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

fn mesh_resolution(appearance: GalaxyAppearance) -> (usize, usize) {
    match appearance {
        GalaxyAppearance::CompactElliptical
        | GalaxyAppearance::DiffuseElliptical
        | GalaxyAppearance::LooseSpiral => (40, 160),
        GalaxyAppearance::LargeMagellanic | GalaxyAppearance::SmallMagellanic => (96, 384),
        GalaxyAppearance::M81Spiral
        | GalaxyAppearance::M101FaceOn
        | GalaxyAppearance::M51Whirlpool
        | GalaxyAppearance::M51Companion
        | GalaxyAppearance::NGC253EdgeOn => (56, 224),
    }
}

fn outer_opacity(radius: f32, angle: f32, appearance: GalaxyAppearance) -> f32 {
    let fade_start = match appearance {
        GalaxyAppearance::CompactElliptical
        | GalaxyAppearance::DiffuseElliptical
        | GalaxyAppearance::LargeMagellanic
        | GalaxyAppearance::SmallMagellanic
        | GalaxyAppearance::M51Companion => STARFIELD_FIXTURE_EDGE_FADE_START,
        GalaxyAppearance::LooseSpiral => 0.68,
        GalaxyAppearance::M81Spiral | GalaxyAppearance::M51Whirlpool => 0.66,
        GalaxyAppearance::M101FaceOn => 0.58,
        GalaxyAppearance::NGC253EdgeOn => 0.55,
    };
    let edge_variation = 0.025 * (3.0 * angle + 0.8).sin() + 0.015 * (5.0 * angle - 1.1).cos();
    1.0 - smootherstep(fade_start + edge_variation, 1.0, radius)
}

fn deformed_point(radius: f32, angle: f32, appearance: GalaxyAppearance) -> Vec2 {
    let outer_weight = smoothstep(0.2, 1.0, radius);
    let warp = match appearance {
        GalaxyAppearance::CompactElliptical => 0.012,
        GalaxyAppearance::DiffuseElliptical => 0.022,
        GalaxyAppearance::LooseSpiral => 0.035,
        GalaxyAppearance::LargeMagellanic => 0.095,
        GalaxyAppearance::SmallMagellanic => 0.11,
        GalaxyAppearance::M81Spiral => 0.025,
        GalaxyAppearance::M101FaceOn => 0.060,
        GalaxyAppearance::M51Whirlpool => 0.040,
        GalaxyAppearance::M51Companion => 0.075,
        GalaxyAppearance::NGC253EdgeOn => 0.035,
    };
    let edge = edge_radius(angle, appearance);
    let radius_scale = 1.0 + outer_weight * (edge - 1.0);
    let twist = match appearance {
        GalaxyAppearance::CompactElliptical => 0.0,
        GalaxyAppearance::DiffuseElliptical => 0.015,
        GalaxyAppearance::LooseSpiral => 0.05,
        GalaxyAppearance::LargeMagellanic | GalaxyAppearance::SmallMagellanic => 0.09,
        GalaxyAppearance::M81Spiral => 0.025,
        GalaxyAppearance::M101FaceOn => 0.055,
        GalaxyAppearance::M51Whirlpool => 0.045,
        GalaxyAppearance::M51Companion => 0.065,
        GalaxyAppearance::NGC253EdgeOn => 0.03,
    };
    let twisted_angle = angle + twist * outer_weight * radius * (2.0 * angle + 0.4).sin();
    let vertical_warp = warp * outer_weight * radius * (2.0 * angle - 0.8).sin();
    let offset = match appearance {
        GalaxyAppearance::LargeMagellanic => Vec2::new(0.0, 0.025 * outer_weight),
        GalaxyAppearance::SmallMagellanic => Vec2::new(0.035 * outer_weight, -0.01 * outer_weight),
        _ => Vec2::ZERO,
    };
    Vec2::new(
        radius * radius_scale * twisted_angle.cos(),
        radius * radius_scale * twisted_angle.sin() + vertical_warp,
    ) + offset
}

fn edge_radius(angle: f32, appearance: GalaxyAppearance) -> f32 {
    let wobble = match appearance {
        GalaxyAppearance::CompactElliptical => 0.025,
        GalaxyAppearance::DiffuseElliptical => 0.045,
        GalaxyAppearance::LooseSpiral => 0.065,
        GalaxyAppearance::LargeMagellanic => 0.14,
        GalaxyAppearance::SmallMagellanic => 0.17,
        GalaxyAppearance::M81Spiral => 0.045,
        GalaxyAppearance::M101FaceOn => 0.10,
        GalaxyAppearance::M51Whirlpool => 0.065,
        GalaxyAppearance::M51Companion => 0.10,
        GalaxyAppearance::NGC253EdgeOn => 0.08,
    };
    1.0 + wobble * (3.0 * angle + 0.5).sin()
        + wobble * 0.58 * (5.0 * angle - 1.1).cos()
        + wobble * 0.27 * (8.0 * angle + 0.3).sin()
}

fn surface_emission(point: Vec2, appearance: GalaxyAppearance) -> Vec3 {
    let radius = point.length();
    let angle = point.y.atan2(point.x);
    let edge_fade_start = match appearance {
        GalaxyAppearance::CompactElliptical | GalaxyAppearance::DiffuseElliptical => {
            STARFIELD_FIXTURE_EDGE_FADE_START
        }
        GalaxyAppearance::LooseSpiral => 0.66,
        GalaxyAppearance::LargeMagellanic | GalaxyAppearance::SmallMagellanic => {
            STARFIELD_FIXTURE_EDGE_FADE_START
        }
        GalaxyAppearance::M81Spiral => 0.65,
        GalaxyAppearance::M101FaceOn => 0.53,
        GalaxyAppearance::M51Whirlpool => 0.62,
        GalaxyAppearance::M51Companion => 0.68,
        GalaxyAppearance::NGC253EdgeOn => 0.52,
    };
    let normalized_radius = radius / edge_radius(angle, appearance).max(0.7);
    let edge_fade = 1.0 - smoothstep(edge_fade_start, 1.0, normalized_radius);
    let broad_texture =
        (6.2 * point.x + 2.7 * point.y + 0.4).sin() * (5.1 * point.y - 1.4 * point.x).cos();
    let fine_texture =
        (12.0 * point.x - 3.8 * point.y + 0.7).sin() * (9.0 * point.y + 2.1 * point.x).cos();
    let mottling = (1.0 + 0.18 * broad_texture + 0.08 * fine_texture).clamp(0.55, 1.35);
    let spiral_phase = angle + 1.6 * normalized_radius.max(0.08).ln() + 0.3;
    let arm_count = if matches!(appearance, GalaxyAppearance::LooseSpiral) {
        3.0
    } else {
        2.0
    };
    let arms = (0.5 + 0.5 * (arm_count * spiral_phase).cos()).powf(4.0);
    let disk = (-1.9 * normalized_radius).exp() * edge_fade * mottling;
    let neutral = Vec3::new(0.62, 0.67, 0.75);

    match appearance {
        GalaxyAppearance::CompactElliptical => {
            let core = 1.45 * (-(radius / 0.25).powi(2)).exp();
            let halo = 0.24 * (-2.4 * radius).exp() * edge_fade * (0.92 + 0.08 * mottling);
            Vec3::new(1.0, 0.87, 0.69) * core + neutral * halo
        }
        GalaxyAppearance::DiffuseElliptical => {
            let core = 0.62 * (-(radius / 0.31).powi(2)).exp();
            let halo = 0.17 * (-1.5 * normalized_radius).exp() * edge_fade * mottling;
            let dust_lane = (0.5 + 0.5 * (2.0 * spiral_phase + 0.8).cos()).powf(6.0);
            Vec3::new(0.98, 0.82, 0.65) * core + neutral * halo * (1.0 - 0.12 * dust_lane)
        }
        GalaxyAppearance::LooseSpiral => {
            let bulge = 0.48 * (-(radius / 0.20).powi(2)).exp();
            let disk_light = 0.13 * disk;
            let arms = 0.12 * disk * arms;
            Vec3::new(1.0, 0.83, 0.64) * bulge
                + neutral * disk_light
                + Vec3::new(0.48, 0.61, 0.82) * arms
                + gas_emission(point, &M33_GAS)
        }
        GalaxyAppearance::LargeMagellanic => {
            let bulge = 0.20 * (-(radius / 0.28).powi(2)).exp();
            let bar = elongated_glow(point, Vec2::new(-0.08, 0.025), 0.48, 0.12, 0.19, -0.12);
            let irregular_disk =
                0.065 * disk * (0.64 + 0.48 * broad_texture + 0.16 * arms).max(0.14);
            Vec3::new(0.98, 0.81, 0.63) * bulge
                + Vec3::new(0.85, 0.70, 0.49) * bar
                + Vec3::new(0.57, 0.65, 0.76) * irregular_disk
                + large_magellanic_emission(point)
        }
        GalaxyAppearance::SmallMagellanic => {
            let core = 0.16 * (-(radius / 0.30).powi(2)).exp();
            let bar = elongated_glow(point, Vec2::new(-0.20, 0.015), 0.43, 0.14, 0.14, 0.16);
            let wing = elongated_glow(point, Vec2::new(0.45, 0.20), 0.31, 0.15, 0.09, 0.45);
            let diffuse_body =
                0.06 * disk * (0.58 + 0.55 * broad_texture + 0.18 * fine_texture).max(0.10);
            Vec3::new(0.92, 0.79, 0.66) * core
                + Vec3::new(0.72, 0.67, 0.59) * bar
                + Vec3::new(0.55, 0.63, 0.78) * wing
                + Vec3::new(0.57, 0.65, 0.76) * diffuse_body
                + small_magellanic_emission(point)
        }
        GalaxyAppearance::M81Spiral
        | GalaxyAppearance::M101FaceOn
        | GalaxyAppearance::M51Whirlpool
        | GalaxyAppearance::M51Companion
        | GalaxyAppearance::NGC253EdgeOn => catalogued_emission(point, appearance),
    }
}

fn elongated_glow(
    point: Vec2,
    center: Vec2,
    length: f32,
    width: f32,
    intensity: f32,
    angle: f32,
) -> f32 {
    let delta = point - center;
    let (sin_angle, cos_angle) = angle.sin_cos();
    let along = delta.x * cos_angle + delta.y * sin_angle;
    let across = -delta.x * sin_angle + delta.y * cos_angle;
    intensity * (-0.5 * ((along / length).powi(2) + (across / width).powi(2))).exp()
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smootherstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
