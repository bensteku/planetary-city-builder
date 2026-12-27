use super::super::state::SharedSphereMeshes;
use super::accretion_disk::create_accretion_disk_mesh;
use super::pulsar_beams::create_pulsar_beam_mesh;
use super::star_atmosphere_strands::{
    create_star_atmosphere_strand_mesh, create_star_filament_mesh,
};
use super::star_corona_fans::create_star_streamer_fan_mesh;
use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Handle, Mesh};
use std::collections::HashMap;

const SPHERE_LOD_BASE_SUBDIVISIONS: u32 = 2;
pub(in crate::presentation::scene) const SPHERE_LOD_BASE_DIAMETER_PX: f32 = 24.0;
pub(in crate::presentation::scene) const SPHERE_LOD_LEVEL_COUNT: usize = 5;

// Each finer sphere stores the position on its parent icosphere at every
// vertex. The vertex shader morphs from those parent positions to the refined
// sphere across a projected-size interval, so LOD changes preserve the outline.
pub(in crate::presentation::scene) fn create_sphere_lod_meshes(
    meshes: &mut Assets<Mesh>,
) -> SharedSphereMeshes {
    let golden_ratio = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut vertices = vec![
        Vec3::new(-1.0, golden_ratio, 0.0),
        Vec3::new(1.0, golden_ratio, 0.0),
        Vec3::new(-1.0, -golden_ratio, 0.0),
        Vec3::new(1.0, -golden_ratio, 0.0),
        Vec3::new(0.0, -1.0, golden_ratio),
        Vec3::new(0.0, 1.0, golden_ratio),
        Vec3::new(0.0, -1.0, -golden_ratio),
        Vec3::new(0.0, 1.0, -golden_ratio),
        Vec3::new(golden_ratio, 0.0, -1.0),
        Vec3::new(golden_ratio, 0.0, 1.0),
        Vec3::new(-golden_ratio, 0.0, -1.0),
        Vec3::new(-golden_ratio, 0.0, 1.0),
    ]
    .into_iter()
    .map(Vec3::normalize)
    .collect::<Vec<_>>();
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ]
    .into_iter()
    .map(|face| face.map(|index| index as u32))
    .collect::<Vec<_>>();
    orient_sphere_faces_outward(&vertices, &mut faces);

    let mut levels = Vec::with_capacity(SPHERE_LOD_LEVEL_COUNT);
    let maximum_subdivision = SPHERE_LOD_BASE_SUBDIVISIONS + SPHERE_LOD_LEVEL_COUNT as u32 - 1;
    for subdivision in 1..=maximum_subdivision {
        let mut midpoint_cache = HashMap::with_capacity(faces.len());
        let mut child_vertices = vertices.clone();
        let mut parent_a_positions = vertices.clone();
        let mut parent_b_positions = vertices.clone();
        let mut child_faces = Vec::with_capacity(faces.len() * 4);

        for [a, b, c] in faces.iter().copied() {
            let ab = sphere_midpoint(
                a,
                b,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            let bc = sphere_midpoint(
                b,
                c,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            let ca = sphere_midpoint(
                c,
                a,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            child_faces.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }

        vertices = child_vertices;
        faces = child_faces;
        if subdivision >= SPHERE_LOD_BASE_SUBDIVISIONS {
            let (parent_a, parent_b) = if subdivision == SPHERE_LOD_BASE_SUBDIVISIONS {
                (&vertices, &vertices)
            } else {
                (&parent_a_positions, &parent_b_positions)
            };
            levels.push(meshes.add(icosphere_mesh(&vertices, parent_a, parent_b, &faces)));
        }
    }

    let levels: [Handle<Mesh>; SPHERE_LOD_LEVEL_COUNT] = levels
        .try_into()
        .unwrap_or_else(|_| panic!("sphere LOD generator produced the wrong level count"));
    SharedSphereMeshes {
        levels,
        atmosphere_strand_topology: meshes.add(create_star_atmosphere_strand_mesh()),
        atmosphere_filament_topology: meshes.add(create_star_filament_mesh()),
        atmosphere_streamer_topology: meshes.add(create_star_streamer_fan_mesh()),
        pulsar_beam_topology: meshes.add(create_pulsar_beam_mesh()),
        accretion_disk_topology: create_accretion_disk_mesh(meshes),
    }
}

fn sphere_midpoint(
    first: u32,
    second: u32,
    parent_vertices: &[Vec3],
    child_vertices: &mut Vec<Vec3>,
    parent_a_positions: &mut Vec<Vec3>,
    parent_b_positions: &mut Vec<Vec3>,
    midpoint_cache: &mut HashMap<(u32, u32), u32>,
) -> u32 {
    let edge = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    if let Some(&index) = midpoint_cache.get(&edge) {
        return index;
    }

    let first_position = parent_vertices[first as usize];
    let second_position = parent_vertices[second as usize];
    let parent_position = (first_position + second_position) * 0.5;
    let index = child_vertices.len() as u32;
    child_vertices.push(parent_position.normalize());
    parent_a_positions.push(first_position);
    parent_b_positions.push(second_position);
    midpoint_cache.insert(edge, index);
    index
}

fn orient_sphere_faces_outward(vertices: &[Vec3], faces: &mut [[u32; 3]]) {
    for [a, b, c] in faces {
        let first = vertices[*a as usize];
        let second = vertices[*b as usize];
        let third = vertices[*c as usize];
        if (second - first).cross(third - first).dot(first) < 0.0 {
            std::mem::swap(b, c);
        }
    }
}

fn icosphere_mesh(
    vertices: &[Vec3],
    parent_a_positions: &[Vec3],
    parent_b_positions: &[Vec3],
    faces: &[[u32; 3]],
) -> Mesh {
    let encoded_parent_a = parent_a_positions
        .iter()
        .map(|position| {
            [
                position.x * 0.5 + 0.5,
                position.y * 0.5 + 0.5,
                position.z * 0.5 + 0.5,
                1.0,
            ]
        })
        .collect::<Vec<_>>();
    let encoded_parent_b_uv0 = parent_b_positions
        .iter()
        .map(|position| [position.x * 0.5 + 0.5, position.y * 0.5 + 0.5])
        .collect::<Vec<_>>();
    let encoded_parent_b_uv1 = parent_b_positions
        .iter()
        .map(|position| [position.z * 0.5 + 0.5, 0.0])
        .collect::<Vec<_>>();
    let indices = faces
        .iter()
        .flat_map(|face| face.iter().copied())
        .collect::<Vec<_>>();
    let positions = vertices
        .iter()
        .map(|position| position.to_array())
        .collect::<Vec<_>>();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, encoded_parent_a);
    // UVs are unused by this procedural material and stay available in every
    // Bevy prepass variant; together they carry the second geomorph endpoint.
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, encoded_parent_b_uv0);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, encoded_parent_b_uv1);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub(in crate::presentation::scene) fn sphere_lod_for_projected_diameter(
    projected_diameter_px: f32,
) -> (usize, f32) {
    if !projected_diameter_px.is_finite() || projected_diameter_px < SPHERE_LOD_BASE_DIAMETER_PX {
        return (0, 0.0);
    }

    let mut lower_bound = SPHERE_LOD_BASE_DIAMETER_PX;
    for mesh_lod_index in 1..SPHERE_LOD_LEVEL_COUNT {
        let upper_bound = lower_bound * 2.0;
        if projected_diameter_px < upper_bound {
            let amount = (projected_diameter_px - lower_bound) / (upper_bound - lower_bound);
            return (mesh_lod_index, smoothstep01(amount));
        }
        lower_bound = upper_bound;
    }

    (SPHERE_LOD_LEVEL_COUNT - 1, 1.0)
}

pub(in crate::presentation::scene) fn smoothstep01(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}
