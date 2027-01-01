use super::{interstellar_view::SYSTEM_OCCLUSION_PROXY_RENDER_LAYER, state::RenderProxy};
use bevy::{
    camera::visibility::RenderLayers,
    material::specialize::SpecializedMeshPipelineError,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{Material, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ColorWrites, RenderPipelineDescriptor},
};

#[derive(Asset, AsBindGroup, Clone, TypePath)]
pub(super) struct WorldOcclusionMaterial {}

impl Material for WorldOcclusionMaterial {
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            for target in fragment.targets.iter_mut().flatten() {
                target.write_mask = ColorWrites::empty();
            }
        }
        Ok(())
    }
}

#[derive(Component)]
pub(super) struct WorldOcclusionProxy;

#[derive(Component)]
pub(super) struct WorldOcclusionProxyEntity(Entity);

pub(super) fn synchronize_world_occlusion_proxies(
    mut commands: Commands,
    mut materials: ResMut<Assets<WorldOcclusionMaterial>>,
    mut occlusion_material: Local<Option<Handle<WorldOcclusionMaterial>>>,
    render_proxies: Query<
        (Entity, &Mesh3d, Option<&WorldOcclusionProxyEntity>),
        (With<RenderProxy>, Without<WorldOcclusionProxy>),
    >,
    mut occlusion_meshes: Query<&mut Mesh3d, With<WorldOcclusionProxy>>,
) {
    let material = occlusion_material
        .get_or_insert_with(|| materials.add(WorldOcclusionMaterial {}))
        .clone();

    for (entity, mesh, maybe_occlusion_proxy) in &render_proxies {
        if let Some(WorldOcclusionProxyEntity(occlusion_entity)) = maybe_occlusion_proxy {
            if let Ok(mut occlusion_mesh) = occlusion_meshes.get_mut(*occlusion_entity)
                && occlusion_mesh.0 != mesh.0
            {
                occlusion_mesh.0 = mesh.0.clone();
            }
            continue;
        }

        let occlusion_entity = commands
            .spawn((
                Name::new("world occlusion proxy"),
                WorldOcclusionProxy,
                Mesh3d(mesh.0.clone()),
                MeshMaterial3d(material.clone()),
                RenderLayers::layer(SYSTEM_OCCLUSION_PROXY_RENDER_LAYER),
                Transform::default(),
                Visibility::Inherited,
                ChildOf(entity),
            ))
            .id();
        commands
            .entity(entity)
            .insert(WorldOcclusionProxyEntity(occlusion_entity));
    }
}
