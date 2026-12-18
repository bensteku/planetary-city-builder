use super::super::appearance::RING_MOON_WAKE_PATCH_SLOTS;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Handle, Mesh, Resource};

const ANNULUS_SEGMENT_COUNT: u32 = 512;
const RADIAL_SUBDIVISION_COUNT: u32 = 32;
pub(in crate::presentation) const WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS: u32 = 32;
pub(in crate::presentation) const WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS: u32 = 8;

#[derive(Clone, Resource)]
pub(in crate::presentation::scene) struct SharedRingMesh(
    pub(in crate::presentation::scene) Handle<Mesh>,
);

#[derive(Clone, Resource)]
pub(in crate::presentation::scene) struct SharedRingWakePatchMesh(
    pub(in crate::presentation::scene) Handle<Mesh>,
);

/// Build one reusable flat annulus. The ring shader maps its shared inner edge
/// to each profile's generated inner radius.
pub(in crate::presentation::scene) fn create_ring_mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    let vertices_per_angle = RADIAL_SUBDIVISION_COUNT as usize + 1;
    let vertex_count = (ANNULUS_SEGMENT_COUNT as usize + 1) * vertices_per_angle;
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut indices =
        Vec::with_capacity(ANNULUS_SEGMENT_COUNT as usize * RADIAL_SUBDIVISION_COUNT as usize * 6);

    for segment in 0..=ANNULUS_SEGMENT_COUNT {
        let angle = std::f32::consts::TAU * segment as f32 / ANNULUS_SEGMENT_COUNT as f32;
        let direction = [angle.cos(), angle.sin()];
        for radial_step in 0..=RADIAL_SUBDIVISION_COUNT {
            let radial_fraction = radial_step as f32 / RADIAL_SUBDIVISION_COUNT as f32;
            let radius = 0.5 + radial_fraction * 0.5;
            let position = [direction[0] * radius, direction[1] * radius, 0.0];
            positions.push(position);
            normals.push([0.0, 0.0, 1.0]);
            // These carrier UVs are overwritten by the shader after radial remapping.
            uvs.push([position[0], position[1]]);
        }
    }

    for segment in 0..ANNULUS_SEGMENT_COUNT {
        for radial_step in 0..RADIAL_SUBDIVISION_COUNT {
            let inner = segment * vertices_per_angle as u32 + radial_step;
            let outer = inner + 1;
            let next_inner = inner + vertices_per_angle as u32;
            let next_outer = next_inner + 1;
            // Alternating the split keeps triangle interpolation changes from
            // repeating along the same radial spokes.
            if segment % 2 == 0 {
                indices
                    .extend_from_slice(&[inner, outer, next_outer, inner, next_outer, next_inner]);
            } else {
                indices
                    .extend_from_slice(&[inner, outer, next_inner, outer, next_outer, next_inner]);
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
    mesh.insert_indices(Indices::U32(indices));
    meshes.add(mesh)
}

/// A fixed grid per wake slot. UV1 carries the slot index; UV0 carries stable patch coordinates.
pub(in crate::presentation::scene) fn create_ring_wake_patch_mesh(
    meshes: &mut Assets<Mesh>,
) -> Handle<Mesh> {
    let columns = WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS + 1;
    let rows = WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS + 1;
    let vertices_per_patch = (columns * rows) as usize;
    let mut positions = Vec::with_capacity(vertices_per_patch * RING_MOON_WAKE_PATCH_SLOTS);
    let mut normals = Vec::with_capacity(positions.capacity());
    let mut uvs = Vec::with_capacity(positions.capacity());
    let mut patch_slots = Vec::with_capacity(positions.capacity());
    let mut indices = Vec::with_capacity(
        (WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS * WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS * 6) as usize
            * RING_MOON_WAKE_PATCH_SLOTS,
    );

    for slot in 0..RING_MOON_WAKE_PATCH_SLOTS {
        let base = (slot * vertices_per_patch) as u32;
        for row in 0..=WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS {
            let cross = row as f32 / WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS as f32 * 2.0 - 1.0;
            for column in 0..=WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS {
                let along = column as f32 / WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS as f32 * 2.0 - 1.0;
                positions.push([along, cross, 0.0]);
                normals.push([0.0, 0.0, 1.0]);
                uvs.push([along, cross]);
                patch_slots.push([slot as f32, 0.0]);
            }
        }
        for row in 0..WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS {
            for column in 0..WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS {
                let lower_left = base + row * columns + column;
                let lower_right = lower_left + 1;
                let upper_left = lower_left + columns;
                let upper_right = upper_left + 1;
                indices.extend_from_slice(&[
                    lower_left,
                    lower_right,
                    upper_right,
                    lower_left,
                    upper_right,
                    upper_left,
                ]);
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
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, patch_slots);
    mesh.insert_indices(Indices::U32(indices));
    meshes.add(mesh)
}
