use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Mesh};
use std::collections::HashMap;

use crate::universe::{MINOR_BODY_SHAPE_GENERATOR_VERSION, MinorBodyShapeDescriptor};

#[cfg(feature = "dev-control")]
use super::minor_body_shape_v2::{
    axis_scales as v2_morphology_axis_scales,
    feature_axis_body_local as v2_feature_axis_body_local, morphology_name as v2_morphology_name,
};
use super::{
    minor_body_mesh::MINOR_BODY_LOD_LEVEL_COUNT, minor_body_shape_v1,
    minor_body_shape_v2::MinorBodyShapeProfile,
};

const FIRST_LOD_SUBDIVISION: u32 = 1;
const LAST_LOD_SUBDIVISION: u32 = FIRST_LOD_SUBDIVISION + MINOR_BODY_LOD_LEVEL_COUNT as u32 - 1;

#[derive(Clone, Copy)]
pub(super) struct ShapeSample {
    pub(super) point: Vec3,
    pub(super) normal: Vec3,
}

struct ShapeGenerator {
    seed: u64,
    v2_profile: Option<MinorBodyShapeProfile>,
}

impl ShapeGenerator {
    fn new(descriptor: MinorBodyShapeDescriptor) -> Option<Self> {
        match descriptor.generator_version {
            1 => Some(Self {
                seed: descriptor.seed,
                v2_profile: None,
            }),
            MINOR_BODY_SHAPE_GENERATOR_VERSION => Some(Self {
                seed: descriptor.seed,
                v2_profile: Some(MinorBodyShapeProfile::new(descriptor.seed)),
            }),
            _ => None,
        }
    }

    fn sample(&self, direction: Vec3) -> ShapeSample {
        if let Some(profile) = &self.v2_profile {
            profile.sample(direction)
        } else {
            let point = self.point(direction);
            ShapeSample {
                point,
                normal: point.normalize_or_zero(),
            }
        }
    }

    fn point(&self, direction: Vec3) -> Vec3 {
        if let Some(profile) = &self.v2_profile {
            profile.point(direction)
        } else {
            minor_body_shape_v1::point(direction, self.seed)
        }
    }
}

pub(super) fn create_shape_lods(
    meshes: &mut Assets<Mesh>,
    descriptor: MinorBodyShapeDescriptor,
) -> Option<[bevy::prelude::Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
    let shape = ShapeGenerator::new(descriptor)?;
    let (mut vertices, mut faces) = base_icosphere();
    let mut levels = Vec::with_capacity(MINOR_BODY_LOD_LEVEL_COUNT);

    for subdivision in 1..=LAST_LOD_SUBDIVISION {
        let mut midpoint_cache = HashMap::with_capacity(faces.len());
        let mut child_vertices = vertices.clone();
        let mut parent_a = vertices.clone();
        let mut parent_b = vertices.clone();
        let mut child_faces = Vec::with_capacity(faces.len() * 4);

        for [a, b, c] in faces.iter().copied() {
            let ab = midpoint(
                a,
                b,
                &vertices,
                &mut child_vertices,
                &mut parent_a,
                &mut parent_b,
                &mut midpoint_cache,
            );
            let bc = midpoint(
                b,
                c,
                &vertices,
                &mut child_vertices,
                &mut parent_a,
                &mut parent_b,
                &mut midpoint_cache,
            );
            let ca = midpoint(
                c,
                a,
                &vertices,
                &mut child_vertices,
                &mut parent_a,
                &mut parent_b,
                &mut midpoint_cache,
            );
            child_faces.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }

        vertices = child_vertices;
        faces = child_faces;
        if subdivision >= FIRST_LOD_SUBDIVISION {
            let samples = vertices
                .iter()
                .map(|direction| shape.sample(*direction))
                .collect::<Vec<_>>();
            let positions = samples
                .iter()
                .map(|sample| sample.point.to_array())
                .collect::<Vec<_>>();
            let parent_a = parent_a
                .iter()
                .map(|direction| encode_shape_point(shape.point(*direction)))
                .collect::<Vec<_>>();
            let parent_b = parent_b
                .iter()
                .map(|direction| encode_shape_point(shape.point(*direction)))
                .collect::<Vec<_>>();
            let normals = samples
                .iter()
                .map(|sample| sample.normal.to_array())
                .collect::<Vec<_>>();
            let indices = faces
                .iter()
                .flat_map(|face| face.iter().copied())
                .collect::<Vec<_>>();
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, parent_a);
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_UV_0,
                parent_b.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(),
            );
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_UV_1,
                parent_b.iter().map(|p| [p[2], 0.0]).collect::<Vec<_>>(),
            );
            mesh.insert_indices(Indices::U32(indices));
            levels.push(meshes.add(mesh));
        }
    }

    levels.try_into().ok()
}

#[cfg(feature = "dev-control")]
pub(in crate::presentation) fn morphology_name(
    descriptor: MinorBodyShapeDescriptor,
) -> Option<&'static str> {
    match descriptor.generator_version {
        1 => Some("rounded-v1"),
        MINOR_BODY_SHAPE_GENERATOR_VERSION => Some(v2_morphology_name(descriptor.seed)),
        _ => None,
    }
}

#[cfg(feature = "dev-control")]
pub(in crate::presentation) fn morphology_axis_scales(
    descriptor: MinorBodyShapeDescriptor,
) -> Option<[f32; 3]> {
    match descriptor.generator_version {
        MINOR_BODY_SHAPE_GENERATOR_VERSION => Some(v2_morphology_axis_scales(descriptor.seed)),
        _ => None,
    }
}

#[cfg(feature = "dev-control")]
pub(in crate::presentation) fn morphology_feature_axis_body_local(
    descriptor: MinorBodyShapeDescriptor,
) -> Option<[f32; 3]> {
    match descriptor.generator_version {
        MINOR_BODY_SHAPE_GENERATOR_VERSION => Some(v2_feature_axis_body_local(descriptor.seed)),
        _ => None,
    }
}

fn midpoint(
    first: u32,
    second: u32,
    parent_vertices: &[Vec3],
    child_vertices: &mut Vec<Vec3>,
    parent_a: &mut Vec<Vec3>,
    parent_b: &mut Vec<Vec3>,
    cache: &mut HashMap<(u32, u32), u32>,
) -> u32 {
    let edge = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    if let Some(index) = cache.get(&edge) {
        return *index;
    }
    let a = parent_vertices[first as usize];
    let b = parent_vertices[second as usize];
    let index = child_vertices.len() as u32;
    child_vertices.push((a + b).normalize());
    parent_a.push(a);
    parent_b.push(b);
    cache.insert(edge, index);
    index
}

fn base_icosphere() -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let vertices = [
        Vec3::new(-1.0, phi, 0.0),
        Vec3::new(1.0, phi, 0.0),
        Vec3::new(-1.0, -phi, 0.0),
        Vec3::new(1.0, -phi, 0.0),
        Vec3::new(0.0, -1.0, phi),
        Vec3::new(0.0, 1.0, phi),
        Vec3::new(0.0, -1.0, -phi),
        Vec3::new(0.0, 1.0, -phi),
        Vec3::new(phi, 0.0, -1.0),
        Vec3::new(phi, 0.0, 1.0),
        Vec3::new(-phi, 0.0, -1.0),
        Vec3::new(-phi, 0.0, 1.0),
    ]
    .into_iter()
    .map(Vec3::normalize)
    .collect::<Vec<_>>();
    let mut faces = [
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
    ];
    for [a, b, c] in &mut faces {
        if (vertices[*b] - vertices[*a])
            .cross(vertices[*c] - vertices[*a])
            .dot(vertices[*a])
            < 0.0
        {
            std::mem::swap(b, c);
        }
    }
    (
        vertices,
        faces
            .into_iter()
            .map(|face| face.map(|i| i as u32))
            .collect(),
    )
}

fn encode_shape_point(point: Vec3) -> [f32; 4] {
    [
        point.x * 0.5 + 0.5,
        point.y * 0.5 + 0.5,
        point.z * 0.5 + 0.5,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_descriptors_keep_their_reconstruction_path() {
        let descriptor = MinorBodyShapeDescriptor {
            generator_version: 1,
            seed: 808_103_831_862_489_500,
        };
        let sample = ShapeGenerator::new(descriptor)
            .expect("version 1 remains supported")
            .sample(Vec3::Z);

        assert!(sample.point.is_finite());
        assert!(sample.normal.is_finite());
        assert!(
            ShapeGenerator::new(MinorBodyShapeDescriptor {
                generator_version: 99,
                seed: descriptor.seed,
            })
            .is_none()
        );
    }
}
