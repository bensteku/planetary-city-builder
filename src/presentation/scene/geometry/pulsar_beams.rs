use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Mesh, Vec2, Vec3};

pub(in crate::presentation::scene) const PULSAR_BEAM_STRANDS_PER_POLE: usize = 3;
const BEAM_POLE_COUNT: usize = 2;
const BEAM_PATH_SEGMENTS: usize = 80;
const BEAM_TUBE_SEGMENTS: usize = 10;

/// Shared paired strand topology; the material maps each strand to a delayed cone path.
pub(in crate::presentation::scene) fn create_pulsar_beam_mesh() -> Mesh {
    let rows = BEAM_PATH_SEGMENTS + 1;
    let columns = BEAM_TUBE_SEGMENTS + 1;
    let strand_count = BEAM_POLE_COUNT * PULSAR_BEAM_STRANDS_PER_POLE;
    let vertices_per_strand = rows * columns;
    let vertex_count = strand_count * vertices_per_strand;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut strand_profiles = Vec::with_capacity(vertex_count);
    let mut indices =
        Vec::with_capacity(strand_count * BEAM_PATH_SEGMENTS * BEAM_TUBE_SEGMENTS * 6);

    for pole in 0..BEAM_POLE_COUNT {
        for strand in 0..PULSAR_BEAM_STRANDS_PER_POLE {
            let base_vertex = positions.len() as u32;
            for path_index in 0..=BEAM_PATH_SEGMENTS {
                let along = path_index as f32 / BEAM_PATH_SEGMENTS as f32;
                for tube_index in 0..=BEAM_TUBE_SEGMENTS {
                    let around = tube_index as f32 / BEAM_TUBE_SEGMENTS as f32;
                    positions.push(Vec3::new(along, around, 0.0).to_array());
                    normals.push(Vec3::Z.to_array());
                    uvs.push(Vec2::new(along, around).to_array());
                    strand_profiles.push(Vec2::new(strand as f32, pole as f32).to_array());
                }
            }

            let row_width = columns as u32;
            for path_index in 0..BEAM_PATH_SEGMENTS as u32 {
                for tube_index in 0..BEAM_TUBE_SEGMENTS as u32 {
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
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, strand_profiles);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
