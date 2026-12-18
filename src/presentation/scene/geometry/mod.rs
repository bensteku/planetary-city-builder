mod minor_body_interaction_envelope;
mod minor_body_mesh;
mod minor_body_shape;
mod minor_body_shape_noise;
mod minor_body_shape_v2;
mod orbit;
mod orbit_tessellation;
mod ring_mesh;
mod sphere_mesh;

pub(in crate::presentation) use crate::universe::MINOR_BODY_SHAPE_GENERATOR_VERSION;
pub(in crate::presentation) use minor_body_interaction_envelope::MinorBodyInteractionEnvelope;
pub(in crate::presentation) use minor_body_mesh::{
    MINOR_BODY_LOD_LEVEL_COUNT, MinorBodyShapeMeshCache,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use minor_body_shape::{
    morphology_axis_scales as minor_body_shape_axis_scales,
    morphology_feature_axis_body_local as minor_body_shape_feature_axis_body_local,
    morphology_name as minor_body_shape_morphology,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use minor_body_shape_v2::MINOR_BODY_SHAPE_TUNING;
pub(in crate::presentation::scene) use orbit::orbit_color;
pub(in crate::presentation::scene) use orbit_tessellation::adaptive_orbit_path_points;
pub(in crate::presentation::scene) use ring_mesh::{
    SharedRingMesh, SharedRingWakePatchMesh, create_ring_mesh, create_ring_wake_patch_mesh,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use ring_mesh::{
    WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS, WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS,
};
pub(in crate::presentation::scene) use sphere_mesh::{
    SPHERE_LOD_LEVEL_COUNT, create_sphere_lod_meshes, smoothstep01,
    sphere_lod_for_projected_diameter,
};
