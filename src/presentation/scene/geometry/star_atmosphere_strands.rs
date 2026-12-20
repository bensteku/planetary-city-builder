use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Mesh, Vec2, Vec3};

pub(in crate::presentation) const STAR_PROMINENCE_LOOP_COUNT: usize = 8;
pub(in crate::presentation) const STAR_JET_COUNT: usize = 3;
const LOOP_PATH_SEGMENTS: usize = 112;
const LOOP_TUBE_SEGMENTS: usize = 12;
const STAR_ATMOSPHERE_STRAND_COUNT: usize = STAR_PROMINENCE_LOOP_COUNT + STAR_JET_COUNT;

/// Builds reusable loop and jet topology; the star shader supplies each strand's shape.
pub(in crate::presentation::scene) fn create_star_atmosphere_strand_mesh() -> Mesh {
    let vertices_per_loop = (LOOP_PATH_SEGMENTS + 1) * (LOOP_TUBE_SEGMENTS + 1);
    let vertex_count = STAR_ATMOSPHERE_STRAND_COUNT * vertices_per_loop;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut loop_indices = Vec::with_capacity(vertex_count);
    let mut indices = Vec::with_capacity(
        STAR_ATMOSPHERE_STRAND_COUNT * LOOP_PATH_SEGMENTS * LOOP_TUBE_SEGMENTS * 6,
    );

    for (strand_kind, strand_count) in [(0.0, STAR_PROMINENCE_LOOP_COUNT), (1.0, STAR_JET_COUNT)] {
        for strand_index in 0..strand_count {
            let base_vertex = positions.len() as u32;

            for path_index in 0..=LOOP_PATH_SEGMENTS {
                let along = path_index as f32 / LOOP_PATH_SEGMENTS as f32;
                for tube_index in 0..=LOOP_TUBE_SEGMENTS {
                    let around = tube_index as f32 / LOOP_TUBE_SEGMENTS as f32;
                    positions
                        .push(Vec3::new((along - 0.5) * 3.0, (around - 0.5) * 3.0, 0.0).to_array());
                    normals.push(Vec3::Z.to_array());
                    uvs.push(Vec2::new(along, around).to_array());
                    loop_indices.push(Vec2::new(strand_index as f32, strand_kind).to_array());
                }
            }

            let row_width = (LOOP_TUBE_SEGMENTS + 1) as u32;
            for path_index in 0..LOOP_PATH_SEGMENTS as u32 {
                for tube_index in 0..LOOP_TUBE_SEGMENTS as u32 {
                    let a = base_vertex + path_index * row_width + tube_index;
                    let b = a + 1;
                    let c = a + row_width;
                    let d = c + 1;
                    indices.extend_from_slice(&[a, c, b, b, c, d]);
                }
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
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, loop_indices);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
