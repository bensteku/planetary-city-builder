use bevy::prelude::{Assets, Handle, Mesh, Resource};
use std::collections::HashMap;

use crate::universe::MinorBodyShapeDescriptor;

use super::{
    minor_body_interaction_envelope::MinorBodyInteractionEnvelope,
    minor_body_shape::create_shape_lods,
};

pub(in crate::presentation) const MINOR_BODY_LOD_LEVEL_COUNT: usize = 4;
const MAX_CACHED_SHAPES: usize = 128;

/// Meshes are presentation products keyed by the durable shape descriptor.
/// The entry cap exceeds the generator's maximum current minor-moon population.
#[derive(Resource, Default)]
pub(in crate::presentation) struct MinorBodyShapeMeshCache {
    entries: HashMap<(u32, u64), MinorBodyShapeProducts>,
}

struct MinorBodyShapeProducts {
    mesh_levels: [Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT],
    interaction_envelope: MinorBodyInteractionEnvelope,
}

impl MinorBodyShapeMeshCache {
    pub(in crate::presentation::scene) fn get_or_create(
        &mut self,
        descriptor: MinorBodyShapeDescriptor,
        meshes: &mut Assets<Mesh>,
    ) -> Option<[Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
        let key = (descriptor.generator_version, descriptor.seed);
        if let Some(levels) = self.entries.get(&key) {
            return Some(levels.mesh_levels.clone());
        }
        if self.entries.len() >= MAX_CACHED_SHAPES {
            return None;
        }

        let (mesh_levels, interaction_envelope) = create_shape_lods(meshes, descriptor)?;
        self.entries.insert(
            key,
            MinorBodyShapeProducts {
                mesh_levels: mesh_levels.clone(),
                interaction_envelope,
            },
        );
        Some(mesh_levels)
    }

    pub(in crate::presentation::scene) fn get(
        &self,
        descriptor: MinorBodyShapeDescriptor,
    ) -> Option<&[Handle<Mesh>; MINOR_BODY_LOD_LEVEL_COUNT]> {
        self.entries
            .get(&(descriptor.generator_version, descriptor.seed))
            .map(|products| &products.mesh_levels)
    }

    pub(in crate::presentation::scene) fn interaction_envelope(
        &self,
        descriptor: MinorBodyShapeDescriptor,
    ) -> Option<MinorBodyInteractionEnvelope> {
        self.entries
            .get(&(descriptor.generator_version, descriptor.seed))
            .map(|products| products.interaction_envelope)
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
            .mesh_levels
            .iter()
            .position(|cached| cached == handle)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn capacity(&self) -> usize {
        MAX_CACHED_SHAPES
    }

    pub(in crate::presentation::scene) fn clear(&mut self, meshes: &mut Assets<Mesh>) {
        for products in self.entries.drain().map(|(_, products)| products) {
            for mesh in products.mesh_levels {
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
        let next_key = (next.generator_version, next.seed);
        if self.entries.contains_key(&next_key) {
            return true;
        }

        let previous_key = (previous.generator_version, previous.seed);
        let can_reuse_previous = !previous_is_shared && self.entries.contains_key(&previous_key);
        if self.entries.len() >= MAX_CACHED_SHAPES && !can_reuse_previous {
            return false;
        }

        // Build the replacement before evicting the current descriptor so a
        // rejected shape build leaves the old mesh and envelope available.
        let Some((mesh_levels, interaction_envelope)) = create_shape_lods(meshes, next) else {
            return false;
        };
        if can_reuse_previous {
            self.remove(previous, meshes);
        }
        self.entries.insert(
            next_key,
            MinorBodyShapeProducts {
                mesh_levels,
                interaction_envelope,
            },
        );
        true
    }

    fn remove(&mut self, descriptor: MinorBodyShapeDescriptor, meshes: &mut Assets<Mesh>) {
        if let Some(levels) = self
            .entries
            .remove(&(descriptor.generator_version, descriptor.seed))
        {
            for mesh in levels.mesh_levels {
                meshes.remove(mesh.id());
            }
        }
    }
}
