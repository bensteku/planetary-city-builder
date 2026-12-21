use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Mesh, Vec2, Vec3};

pub(in crate::presentation) const STAR_PROMINENCE_LOOP_COUNT: usize = 8;
pub(in crate::presentation) const STAR_JET_COUNT: usize = 3;
pub(in crate::presentation) const STAR_FILAMENT_COUNT: usize = 4;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const STAR_FILAMENT_SITE_INDICES: [usize; STAR_FILAMENT_COUNT] =
    [0, 2, 4, 6];
const LOOP_PATH_SEGMENTS: usize = 112;
const LOOP_TUBE_SEGMENTS: usize = 12;

/// Builds reusable hot loop and jet topology; the star shader supplies each strand's shape.
pub(in crate::presentation::scene) fn create_star_atmosphere_strand_mesh() -> Mesh {
    create_star_strand_mesh(&[(0.0, STAR_PROMINENCE_LOOP_COUNT), (1.0, STAR_JET_COUNT)])
}

/// Builds the cool, view-dependent filament topology with its own blend material.
pub(in crate::presentation::scene) fn create_star_filament_mesh() -> Mesh {
    create_star_strand_mesh(&[(2.0, STAR_FILAMENT_COUNT)])
}

fn create_star_strand_mesh(strand_groups: &[(f32, usize)]) -> Mesh {
    let strand_count = strand_groups.iter().map(|(_, count)| count).sum::<usize>();
    let vertices_per_strand = (LOOP_PATH_SEGMENTS + 1) * (LOOP_TUBE_SEGMENTS + 1);
    let vertex_count = strand_count * vertices_per_strand;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut loop_indices = Vec::with_capacity(vertex_count);
    let mut indices =
        Vec::with_capacity(strand_count * LOOP_PATH_SEGMENTS * LOOP_TUBE_SEGMENTS * 6);

    for (strand_kind, strand_count) in strand_groups.iter().copied() {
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
