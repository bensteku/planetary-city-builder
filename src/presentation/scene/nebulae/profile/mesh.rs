use super::super::NebulaProfile;
use super::NebulaAppearance;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

const RADIAL_RINGS: usize = 72;
const ANGULAR_SEGMENTS: usize = 288;

pub(in crate::presentation::scene::nebulae) fn nebula_mesh(profile: NebulaProfile) -> Mesh {
    let vertex_count = 1 + RADIAL_RINGS * ANGULAR_SEGMENTS;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut colors = Vec::with_capacity(vertex_count);

    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);
    colors.push(
        (nebula_emission(Vec2::ZERO, profile.appearance) * profile.surface_brightness_scale)
            .extend(1.0)
            .to_array(),
    );

    for ring in 1..=RADIAL_RINGS {
        let radius = ring as f32 / RADIAL_RINGS as f32;
        for segment in 0..ANGULAR_SEGMENTS {
            let angle = std::f32::consts::TAU * segment as f32 / ANGULAR_SEGMENTS as f32;
            let point = deformed_point(radius, angle, profile.appearance);
            let opacity = outer_opacity(radius, angle, profile.appearance);
            let color = nebula_emission(point, profile.appearance)
                * (profile.surface_brightness_scale * opacity);
            positions.push(point.extend(0.0).to_array());
            normals.push([0.0, 0.0, 1.0]);
            uvs.push((point * 0.5 + Vec2::splat(0.5)).to_array());
            colors.push(color.extend(opacity).to_array());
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

fn deformed_point(radius: f32, angle: f32, appearance: NebulaAppearance) -> Vec2 {
    let wobble = match appearance {
        NebulaAppearance::Orion => 0.12,
        NebulaAppearance::Lagoon => 0.15,
        NebulaAppearance::Carina => 0.20,
    };
    let edge = 1.0
        + wobble * 0.48 * (3.0 * angle + 0.3).sin()
        + wobble * 0.32 * (5.0 * angle - 1.2).cos()
        + wobble * 0.20 * (9.0 * angle + 0.8).sin();
    let outer_weight = smoothstep(0.18, 1.0, radius);
    let scale = 1.0 + outer_weight * (edge - 1.0);
    let warp = match appearance {
        NebulaAppearance::Orion => 0.025,
        NebulaAppearance::Lagoon => 0.045,
        NebulaAppearance::Carina => 0.07,
    };
    let twist = angle + 0.035 * outer_weight * radius * (2.0 * angle + 0.4).sin();
    Vec2::new(
        radius * scale * twist.cos(),
        radius * scale * twist.sin() + warp * outer_weight * radius * (2.0 * angle - 0.6).sin(),
    )
}

fn outer_opacity(radius: f32, angle: f32, appearance: NebulaAppearance) -> f32 {
    let base_start = match appearance {
        NebulaAppearance::Orion => 0.65,
        NebulaAppearance::Lagoon => 0.60,
        NebulaAppearance::Carina => 0.55,
    };
    let angular_wobble = 0.035 * (3.0 * angle + 0.9).sin() + 0.018 * (7.0 * angle - 1.4).cos();
    1.0 - smootherstep(base_start + angular_wobble, 1.0, radius)
}

fn nebula_emission(point: Vec2, appearance: NebulaAppearance) -> Vec3 {
    let field = gas_mottling(point, appearance);
    match appearance {
        NebulaAppearance::Orion => orion_emission(point, field),
        NebulaAppearance::Lagoon => lagoon_emission(point, field),
        NebulaAppearance::Carina => carina_emission(point, field),
    }
}

fn orion_emission(point: Vec2, field: f32) -> Vec3 {
    let main_wing = soft_ellipse(point, Vec2::new(-0.05, 0.03), Vec2::new(0.70, 0.48));
    let left_wing = soft_ellipse(point, Vec2::new(-0.49, 0.13), Vec2::new(0.37, 0.31));
    let right_wing = soft_ellipse(point, Vec2::new(0.44, -0.02), Vec2::new(0.40, 0.34));
    let reflected_blue = soft_ellipse(point, Vec2::new(-0.11, 0.01), Vec2::new(0.42, 0.34));
    let trapezium = soft_ellipse(point, Vec2::new(0.10, -0.01), Vec2::new(0.10, 0.13));
    let dark_mouth = soft_ellipse(point, Vec2::new(-0.20, -0.10), Vec2::new(0.19, 0.12));
    let cloud = (0.70 + 0.30 * field) * (1.0 - 0.40 * dark_mouth);
    let hydrogen = 0.19 * main_wing + 0.12 * left_wing + 0.13 * right_wing;
    let reflection = 0.18 * reflected_blue * cloud;
    let core = 0.52 * trapezium;
    let stars = embedded_stars(
        point,
        &[
            Vec2::new(0.08, -0.02),
            Vec2::new(0.13, 0.01),
            Vec2::new(0.10, 0.055),
            Vec2::new(0.04, -0.045),
        ],
        0.018,
    );
    Vec3::new(0.46, 0.28, 0.32) * (hydrogen * cloud)
        + Vec3::new(0.31, 0.43, 0.55) * reflection
        + Vec3::new(0.66, 0.72, 0.74) * core
        + Vec3::new(0.48, 0.55, 0.65) * stars
}

fn lagoon_emission(point: Vec2, field: f32) -> Vec3 {
    let broad_haze = soft_ellipse(point, Vec2::new(-0.02, 0.02), Vec2::new(0.82, 0.43));
    let western_cloud = soft_ellipse(point, Vec2::new(-0.44, 0.11), Vec2::new(0.39, 0.30));
    let eastern_cloud = soft_ellipse(point, Vec2::new(0.48, -0.04), Vec2::new(0.43, 0.31));
    let hourglass = soft_ellipse(point, Vec2::new(0.23, -0.01), Vec2::new(0.13, 0.15));
    let blue_cavity = soft_ellipse(point, Vec2::new(0.05, 0.04), Vec2::new(0.44, 0.22));
    let dark_lagoon = curved_rift(point, 0.02, 0.06, 0.08, 0.46, 0.18);
    let cloud = (0.72 + 0.28 * field) * (1.0 - dark_lagoon);
    let warm = 0.17 * broad_haze + 0.11 * western_cloud + 0.10 * eastern_cloud;
    let cluster = embedded_stars(
        point,
        &[
            Vec2::new(0.42, 0.05),
            Vec2::new(0.48, -0.03),
            Vec2::new(0.37, -0.10),
            Vec2::new(0.27, 0.11),
            Vec2::new(0.52, 0.13),
        ],
        0.02,
    );
    Vec3::new(0.45, 0.29, 0.20) * (warm * cloud)
        + Vec3::new(0.25, 0.37, 0.49) * (0.16 * blue_cavity * cloud)
        + Vec3::new(0.60, 0.62, 0.56) * (0.43 * hourglass)
        + Vec3::new(0.53, 0.58, 0.67) * cluster
}

fn carina_emission(point: Vec2, field: f32) -> Vec3 {
    let envelope = soft_ellipse(point, Vec2::new(-0.02, 0.02), Vec2::new(0.78, 0.70));
    let amber_walls = soft_ellipse(point, Vec2::new(-0.36, 0.03), Vec2::new(0.40, 0.55))
        + 0.75 * soft_ellipse(point, Vec2::new(0.48, 0.17), Vec2::new(0.39, 0.45));
    let blue_cavity = soft_ellipse(point, Vec2::new(0.12, -0.10), Vec2::new(0.44, 0.42));
    let pink_haze = soft_ellipse(point, Vec2::new(0.02, -0.04), Vec2::new(0.62, 0.50));
    let keyhole = soft_ellipse(point, Vec2::new(-0.08, -0.18), Vec2::new(0.17, 0.14));
    let pillars = soft_ellipse(point, Vec2::new(0.18, -0.48), Vec2::new(0.055, 0.25))
        + 0.8 * soft_ellipse(point, Vec2::new(-0.27, -0.38), Vec2::new(0.06, 0.22))
        + 0.7 * soft_ellipse(point, Vec2::new(0.44, 0.46), Vec2::new(0.07, 0.20));
    let dust = (1.0 - 0.46 * keyhole - 0.30 * pillars).clamp(0.22, 1.0);
    let cloud = (0.74 + 0.26 * field) * envelope * dust;
    let clusters = embedded_stars(
        point,
        &[
            Vec2::new(0.40, 0.10),
            Vec2::new(0.47, 0.03),
            Vec2::new(-0.24, 0.18),
            Vec2::new(-0.34, -0.04),
            Vec2::new(0.17, -0.12),
        ],
        0.021,
    );
    Vec3::new(0.46, 0.29, 0.16) * (0.20 * amber_walls * cloud)
        + Vec3::new(0.28, 0.41, 0.55) * (0.18 * blue_cavity * cloud)
        + Vec3::new(0.47, 0.27, 0.27) * (0.13 * pink_haze * cloud)
        + Vec3::new(0.65, 0.62, 0.53) * clusters
}

fn soft_ellipse(point: Vec2, center: Vec2, radius: Vec2) -> f32 {
    let delta = point - center;
    (-0.5 * ((delta.x / radius.x).powi(2) + (delta.y / radius.y).powi(2))).exp()
}

fn curved_rift(
    point: Vec2,
    center_y: f32,
    width: f32,
    bend: f32,
    half_length: f32,
    strength: f32,
) -> f32 {
    let along = point.x;
    let across = point.y - center_y - bend * along * along - 0.025 * (4.0 * along).sin();
    let lane = (-0.5 * (across / width).powi(2)).exp();
    let envelope = (-0.5 * (along / half_length).powi(4)).exp();
    strength * lane * envelope
}

fn embedded_stars(point: Vec2, centers: &[Vec2], radius: f32) -> f32 {
    centers.iter().fold(0.0, |sum, center| {
        let normalized_distance = point.distance_squared(*center) / radius.powi(2);
        sum + 0.16 * (-0.5 * normalized_distance).exp()
    })
}

fn gas_mottling(point: Vec2, appearance: NebulaAppearance) -> f32 {
    let phase = match appearance {
        NebulaAppearance::Orion => 0.4,
        NebulaAppearance::Lagoon => 1.7,
        NebulaAppearance::Carina => 2.9,
    };
    let broad = (5.2 * point.x + 2.3 * point.y + phase).sin()
        * (4.3 * point.y - 1.8 * point.x - phase).cos();
    let fine =
        (11.0 * point.x - 3.2 * point.y + phase).sin() * (8.4 * point.y + 2.0 * point.x).cos();
    (0.68 + 0.20 * broad + 0.08 * fine).clamp(0.30, 0.96)
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smootherstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}
