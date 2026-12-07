use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Handle, Mesh, Resource};
use std::collections::HashMap;

use crate::universe::MinorBodyShapeDescriptor;

pub(in crate::presentation) const MINOR_BODY_LOD_LEVEL_COUNT: usize = 4;
pub(in crate::presentation) const MINOR_BODY_SHAPE_GENERATOR_VERSION: u32 = 1;
const MAX_CACHED_SHAPES: usize = 128;
const FIRST_LOD_SUBDIVISION: u32 = 1;
const LAST_LOD_SUBDIVISION: u32 = FIRST_LOD_SUBDIVISION + MINOR_BODY_LOD_LEVEL_COUNT as u32 - 1;

#[derive(Clone, Copy)]
pub(in crate::presentation) struct MinorBodyShapeTuning {
    pub(in crate::presentation) axis_scale_base: f32,
    pub(in crate::presentation) axis_scale_variance: f32,
    pub(in crate::presentation) noise_frequencies: [f32; 3],
    pub(in crate::presentation) noise_amplitudes: [f32; 3],
    pub(in crate::presentation) radial_bounds: [f32; 2],
}

pub(in crate::presentation) const MINOR_BODY_SHAPE_TUNING: MinorBodyShapeTuning =
    MinorBodyShapeTuning {
        axis_scale_base: 0.90,
        axis_scale_variance: 0.20,
        noise_frequencies: [2.7, 6.3, 13.1],
        noise_amplitudes: [0.11, 0.045, 0.018],
        radial_bounds: [0.80, 1.20],
    };

/// Meshes are presentation products keyed by the durable shape descriptor.
/// The entry cap exceeds the generator's maximum current minor-moon population.
#[derive(Resource, Default)]
pub(in crate::presentation) struct MinorBodyShapeMeshCache {
    entries: HashMap<(u32, u64), [Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]>,
}

impl MinorBodyShapeMeshCache {
    pub(in crate::presentation::scene) fn get_or_create(
        &mut self,
        descriptor: MinorBodyShapeDescriptor,
        meshes: &mut Assets<Mesh>,
    ) -> Option<[Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
        if descriptor.generator_version != MINOR_BODY_SHAPE_GENERATOR_VERSION {
            return None;
        }
        let key = (descriptor.generator_version, descriptor.seed);
        if let Some(levels) = self.entries.get(&key) {
            return Some(levels.clone());
        }
        if self.entries.len() >= MAX_CACHED_SHAPES {
            return None;
        }

        let levels = create_shape_lods(meshes, descriptor.seed)?;
        self.entries.insert(key, levels.clone());
        Some(levels)
    }

    pub(in crate::presentation::scene) fn get(
        &self,
        descriptor: MinorBodyShapeDescriptor,
    ) -> Option<&[Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
        self.entries
            .get(&(descriptor.generator_version, descriptor.seed))
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn entry_count(&self) -> usize {
        self.entries.len()
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn contains(&self, descriptor: MinorBodyShapeDescriptor) -> bool {
        self.entries
            .contains_key(&(descriptor.generator_version, descriptor.seed))
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn capacity(&self) -> usize {
        MAX_CACHED_SHAPES
    }

    pub(in crate::presentation::scene) fn clear(&mut self, meshes: &mut Assets<Mesh>) {
        for levels in self.entries.drain().map(|(_, levels)| levels) {
            for mesh in levels {
                meshes.remove(mesh.id());
            }
        }
    }

    pub(in crate::presentation::scene) fn replace_descriptor(
        &mut self,
        previous: MinorBodyShapeDescriptor,
        next: MinorBodyShapeDescriptor,
        previous_is_shared: bool,
        meshes: &mut Assets<Mesh>,
    ) -> bool {
        if self
            .entries
            .contains_key(&(next.generator_version, next.seed))
        {
            return true;
        }

        let can_reuse_previous = !previous_is_shared
            && self
                .entries
                .contains_key(&(previous.generator_version, previous.seed));
        if self.entries.len() >= MAX_CACHED_SHAPES && !can_reuse_previous {
            return false;
        }
        if can_reuse_previous {
            self.remove(previous, meshes);
        }
        self.get_or_create(next, meshes).is_some()
    }

    fn remove(&mut self, descriptor: MinorBodyShapeDescriptor, meshes: &mut Assets<Mesh>) {
        if let Some(levels) = self
            .entries
            .remove(&(descriptor.generator_version, descriptor.seed))
        {
            for mesh in levels {
                meshes.remove(mesh.id());
            }
        }
    }
}

fn create_shape_lods(
    meshes: &mut Assets<Mesh>,
    seed: u64,
) -> Option<[Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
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
            let positions = vertices
                .iter()
                .map(|direction| shape_point(*direction, seed).to_array())
                .collect::<Vec<_>>();
            let parent_a = parent_a
                .iter()
                .map(|direction| encode_shape_point(shape_point(*direction, seed)))
                .collect::<Vec<_>>();
            let parent_b = parent_b
                .iter()
                .map(|direction| encode_shape_point(shape_point(*direction, seed)))
                .collect::<Vec<_>>();
            let normals = positions
                .iter()
                .map(|position| Vec3::from_array(*position).normalize_or_zero().to_array())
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

fn shape_point(direction: Vec3, seed: u64) -> Vec3 {
    let axis = Vec3::new(
        MINOR_BODY_SHAPE_TUNING.axis_scale_base
            + hash_unit(seed ^ 0x17a2_8b31) * MINOR_BODY_SHAPE_TUNING.axis_scale_variance,
        MINOR_BODY_SHAPE_TUNING.axis_scale_base
            + hash_unit(seed ^ 0x63d9_4f05) * MINOR_BODY_SHAPE_TUNING.axis_scale_variance,
        MINOR_BODY_SHAPE_TUNING.axis_scale_base
            + hash_unit(seed ^ 0xb5c0_2e79) * MINOR_BODY_SHAPE_TUNING.axis_scale_variance,
    );
    let scaled = direction * axis;
    let broad = value_noise(
        scaled * MINOR_BODY_SHAPE_TUNING.noise_frequencies[0],
        seed ^ 0x9e37_79b9_7f4a_7c15,
    );
    let mid = value_noise(
        scaled * MINOR_BODY_SHAPE_TUNING.noise_frequencies[1],
        seed ^ 0xd1b5_4a32_d192_ed03,
    );
    let fine = value_noise(
        scaled * MINOR_BODY_SHAPE_TUNING.noise_frequencies[2],
        seed ^ 0x94d0_49bb_1331_11eb,
    );
    let radius = (1.0
        + MINOR_BODY_SHAPE_TUNING.noise_amplitudes[0] * broad
        + MINOR_BODY_SHAPE_TUNING.noise_amplitudes[1] * mid
        + MINOR_BODY_SHAPE_TUNING.noise_amplitudes[2] * fine)
        .clamp(
            MINOR_BODY_SHAPE_TUNING.radial_bounds[0],
            MINOR_BODY_SHAPE_TUNING.radial_bounds[1],
        );
    scaled.normalize_or_zero() * radius
}

fn encode_shape_point(point: Vec3) -> [f32; 4] {
    [
        point.x * 0.5 + 0.5,
        point.y * 0.5 + 0.5,
        point.z * 0.5 + 0.5,
        1.0,
    ]
}

fn value_noise(point: Vec3, seed: u64) -> f32 {
    let cell = point.floor().as_ivec3();
    let fraction = point - cell.as_vec3();
    let smooth = fraction * fraction * (Vec3::splat(3.0) - 2.0 * fraction);
    let mut layers = [0.0_f32; 8];
    for z in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                layers[(z * 2 + y) * 2 + x] = hash_lattice(
                    cell.x + x as i32,
                    cell.y + y as i32,
                    cell.z + z as i32,
                    seed,
                );
            }
        }
    }
    let x00 = lerp(layers[0], layers[1], smooth.x);
    let x10 = lerp(layers[2], layers[3], smooth.x);
    let x01 = lerp(layers[4], layers[5], smooth.x);
    let x11 = lerp(layers[6], layers[7], smooth.x);
    lerp(lerp(x00, x10, smooth.y), lerp(x01, x11, smooth.y), smooth.z)
}

fn hash_lattice(x: i32, y: i32, z: i32, seed: u64) -> f32 {
    let mut value = seed
        ^ (x as u32 as u64).wrapping_mul(0x9e37_79b1)
        ^ (y as u32 as u64).wrapping_mul(0x85eb_ca77)
        ^ (z as u32 as u64).wrapping_mul(0xc2b2_ae3d);
    value ^= value >> 30;
    value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^= value >> 31;
    (value >> 40) as f32 / 8_388_607.5 - 1.0
}

fn hash_unit(seed: u64) -> f32 {
    hash_lattice(0, 0, 0, seed) * 0.5 + 0.5
}

fn lerp(a: f32, b: f32, amount: f32) -> f32 {
    a + (b - a) * amount
}
