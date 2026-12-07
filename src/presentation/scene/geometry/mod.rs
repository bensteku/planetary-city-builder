mod minor_body_mesh;
mod orbit;
mod ring_mesh;
mod sphere_mesh;

#[cfg(feature = "dev-control")]
pub(in crate::presentation) use minor_body_mesh::MINOR_BODY_SHAPE_TUNING;
pub(in crate::presentation) use minor_body_mesh::{
    MINOR_BODY_LOD_LEVEL_COUNT, MINOR_BODY_SHAPE_GENERATOR_VERSION, MinorBodyShapeMeshCache,
};
pub(in crate::presentation::scene) use orbit::{
    orbit_color, orbit_line_segment_count, orbit_path_points, projected_orbit_radius_px,
};
pub(in crate::presentation::scene) use ring_mesh::{SharedRingMesh, create_ring_mesh};
pub(in crate::presentation::scene) use sphere_mesh::{
    SPHERE_LOD_LEVEL_COUNT, create_sphere_lod_meshes, smoothstep01,
    sphere_lod_for_projected_diameter,
};
