use bevy::{
    mesh::{Mesh, Mesh3d, VertexAttributeValues},
    prelude::{Assets, Entity, Vec3, World},
};
use serde_json::{Value, json};

use crate::{presentation::scene::MinorBodyShapeMeshCache, universe::MinorBodyShapeDescriptor};

pub(super) fn minor_body_render_mesh_diagnostic(
    world: &World,
    proxy_entity: Entity,
    descriptor: MinorBodyShapeDescriptor,
    shape_cache: &MinorBodyShapeMeshCache,
) -> Value {
    let Some(mesh_component) = world.get::<Mesh3d>(proxy_entity) else {
        return json!({
            "proxy_entity": format!("{proxy_entity:?}"),
            "mesh_component_present": false,
            "matches_cached_shape_lod": false
        });
    };

    let active_handle = &mesh_component.0;
    let cached_lod_index = shape_cache.cached_lod_index(descriptor, active_handle);
    let Some(meshes) = world.get_resource::<Assets<Mesh>>() else {
        return json!({
            "proxy_entity": format!("{proxy_entity:?}"),
            "mesh_component_present": true,
            "mesh_asset_id": format!("{:?}", active_handle.id()),
            "matches_cached_shape_lod": cached_lod_index.is_some(),
            "cached_shape_lod_index": cached_lod_index,
            "mesh_assets_resource_present": false
        });
    };
    let Some(mesh) = meshes.get(active_handle) else {
        return json!({
            "proxy_entity": format!("{proxy_entity:?}"),
            "mesh_component_present": true,
            "mesh_asset_id": format!("{:?}", active_handle.id()),
            "matches_cached_shape_lod": cached_lod_index.is_some(),
            "cached_shape_lod_index": cached_lod_index,
            "mesh_asset_loaded": false
        });
    };

    let mut diagnostic = json!({
        "proxy_entity": format!("{proxy_entity:?}"),
        "mesh_component_present": true,
        "mesh_asset_id": format!("{:?}", active_handle.id()),
        "mesh_asset_loaded": true,
        "matches_cached_shape_lod": cached_lod_index.is_some(),
        "cached_shape_lod_index": cached_lod_index,
    });
    let positions = match mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) {
        Ok(VertexAttributeValues::Float32x3(positions)) => positions,
        Ok(_) => {
            diagnostic["position_attribute_format"] = json!("unsupported");
            return diagnostic;
        }
        Err(_) => {
            diagnostic["position_attribute_format"] = json!("missing");
            return diagnostic;
        }
    };

    if positions.is_empty() {
        diagnostic["position_attribute_format"] = json!("Float32x3");
        diagnostic["vertex_count"] = json!(0);
        return diagnostic;
    }

    let mut minimum = Vec3::splat(f32::INFINITY);
    let mut maximum = Vec3::splat(f32::NEG_INFINITY);
    let mut minimum_radius = f32::INFINITY;
    let mut maximum_radius = 0.0_f32;
    for position in positions {
        let point = Vec3::from_array(*position);
        minimum = minimum.min(point);
        maximum = maximum.max(point);
        let radius = point.length();
        minimum_radius = minimum_radius.min(radius);
        maximum_radius = maximum_radius.max(radius);
    }
    let extent = maximum - minimum;
    let smallest_extent = extent.min_element();
    let extent_ratio =
        (smallest_extent > f32::EPSILON).then_some(extent.max_element() / smallest_extent);
    let radial_ratio = (minimum_radius > f32::EPSILON).then_some(maximum_radius / minimum_radius);

    diagnostic["position_attribute_format"] = json!("Float32x3");
    diagnostic["vertex_count"] = json!(positions.len());
    diagnostic["aabb_min"] = json!(minimum.to_array());
    diagnostic["aabb_max"] = json!(maximum.to_array());
    diagnostic["aabb_extent"] = json!(extent.to_array());
    diagnostic["aabb_extent_ratio"] = json!(extent_ratio);
    diagnostic["vertex_radius_min"] = json!(minimum_radius);
    diagnostic["vertex_radius_max"] = json!(maximum_radius);
    diagnostic["vertex_radius_ratio"] = json!(radial_ratio);
    diagnostic
}
