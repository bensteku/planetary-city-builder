use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Mesh, Vec2, Vec3};

pub(in crate::presentation) const STAR_STREAMER_FAN_COUNT: usize = 3;
const FAN_LENGTH_SEGMENTS: usize = 64;
const FAN_WIDTH_SEGMENTS: usize = 24;

/// Builds three reusable tapered sheets; the star shader supplies each fan's shape.
pub(in crate::presentation::scene) fn create_star_streamer_fan_mesh() -> Mesh {
    let rows = FAN_LENGTH_SEGMENTS + 1;
    let columns = FAN_WIDTH_SEGMENTS + 1;
    let vertices_per_fan = rows * columns;
    let vertex_count = STAR_STREAMER_FAN_COUNT * vertices_per_fan;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut fan_indices = Vec::with_capacity(vertex_count);
    let mut indices =
        Vec::with_capacity(STAR_STREAMER_FAN_COUNT * FAN_LENGTH_SEGMENTS * FAN_WIDTH_SEGMENTS * 6);

    for fan_index in 0..STAR_STREAMER_FAN_COUNT {
        let base_vertex = (fan_index * vertices_per_fan) as u32;
        for length_index in 0..=FAN_LENGTH_SEGMENTS {
            let along = length_index as f32 / FAN_LENGTH_SEGMENTS as f32;
            for width_index in 0..=FAN_WIDTH_SEGMENTS {
                let across = width_index as f32 / FAN_WIDTH_SEGMENTS as f32;
                positions.push(Vec3::new(along, across, 0.0).to_array());
                normals.push(Vec3::Z.to_array());
                uvs.push(Vec2::new(along, across).to_array());
                fan_indices.push(Vec2::new(fan_index as f32, 3.0).to_array());
            }
        }

        let row_width = columns as u32;
        for length_index in 0..FAN_LENGTH_SEGMENTS as u32 {
            for width_index in 0..FAN_WIDTH_SEGMENTS as u32 {
                let a = base_vertex + length_index * row_width + width_index;
                let b = a + 1;
                let c = a + row_width;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, fan_indices);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
