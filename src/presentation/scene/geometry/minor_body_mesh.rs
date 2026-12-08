use bevy::prelude::{Assets, Handle, Mesh, Resource};
use std::collections::HashMap;

use crate::universe::MinorBodyShapeDescriptor;

use super::minor_body_shape::create_shape_lods;

pub(in crate::presentation) const MINOR_BODY_LOD_LEVEL_COUNT: usize = 4;
const MAX_CACHED_SHAPES: usize = 128;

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
        let key = (descriptor.generator_version, descriptor.seed);
        if let Some(levels) = self.entries.get(&key) {
            return Some(levels.clone());
        }
        if self.entries.len() >= MAX_CACHED_SHAPES {
            return None;
        }

        let levels = create_shape_lods(meshes, descriptor)?;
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
    pub(in crate::presentation) fn cached_lod_index(
        &self,
        descriptor: MinorBodyShapeDescriptor,
        handle: &Handle<Mesh>,
    ) -> Option<usize> {
        self.entries
            .get(&(descriptor.generator_version, descriptor.seed))?
            .iter()
            .position(|cached| cached == handle)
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
