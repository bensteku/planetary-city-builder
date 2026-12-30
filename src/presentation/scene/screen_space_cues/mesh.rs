use super::super::unresolved_visibility::is_inside_view_clip;
use super::point_source::PointSourceRenderInput;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

#[derive(Component)]
pub struct ScreenSpaceCueMesh;

#[derive(Clone, Copy)]
struct ScreenSpaceCue {
    corners: [Vec3; 4],
    screen_center: Vec2,
    depth: f32,
    identity: super::point_source::PointSourceIdentity,
    linear_color: Vec3,
}

#[derive(Default)]
pub struct ScreenSpaceCueScratch {
    cues: Vec<ScreenSpaceCue>,
    mesh_has_renderable_cues: bool,
}

#[derive(Clone, Copy)]
pub(super) struct CueRenderView {
    pub(super) camera_position: Vec3,
    pub(super) camera_forward: Vec3,
    pub(super) camera_right: Vec3,
    pub(super) camera_up: Vec3,
    pub(super) clip_from_world: Mat4,
    pub(super) viewport: UVec2,
    pub(super) tangent_half_fov: f32,
}

pub fn spawn_screen_space_cue_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mesh = meshes.add(empty_cue_mesh());
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Name::new("screen-space stellar and reflected cues"),
        ScreenSpaceCueMesh,
        Mesh3d(mesh),
        MeshMaterial3d(material),
        super::super::interstellar_view::background_render_layers(),
        NotShadowCaster,
        Transform::IDENTITY,
        Visibility::Visible,
        NoFrustumCulling,
    ));
}

pub(super) fn append_point_source_cue(
    input: PointSourceRenderInput,
    view: CueRenderView,
    scratch: &mut ScreenSpaceCueScratch,
) -> bool {
    if !input.is_valid() || view.viewport.x == 0 || view.viewport.y == 0 {
        return false;
    }
    let depth = (input.world_position - view.camera_position).dot(view.camera_forward);
    if !depth.is_finite() || depth <= 0.0 {
        return false;
    }
    let clip_center = view.clip_from_world * input.world_position.extend(1.0);
    if !is_inside_view_clip(clip_center) {
        return false;
    }
    let half_size_world = world_half_size_for_pixels(
        depth,
        view.tangent_half_fov,
        input.diameter_px,
        view.viewport.y as f32,
    );
    if !half_size_world.is_finite() || half_size_world <= 0.0 {
        return false;
    }
    let screen_center = clip_to_screen(clip_center, view.viewport);
    let linear_color = input.linear_color * input.linear_intensity;
    if !screen_center.is_finite() || !linear_color.is_finite() {
        return false;
    }
    let center = input.world_position;
    scratch.cues.push(ScreenSpaceCue {
        corners: [
            center - view.camera_right * half_size_world - view.camera_up * half_size_world,
            center + view.camera_right * half_size_world - view.camera_up * half_size_world,
            center + view.camera_right * half_size_world + view.camera_up * half_size_world,
            center - view.camera_right * half_size_world + view.camera_up * half_size_world,
        ],
        screen_center,
        depth,
        identity: input.identity,
        linear_color,
    });
    true
}

pub(super) fn finish_point_source_cues(
    cue_mesh: &Mesh3d,
    meshes: &mut Assets<Mesh>,
    scratch: &mut ScreenSpaceCueScratch,
    camera_forward: Vec3,
) {
    scratch.cues.sort_unstable_by(|left, right| {
        left.screen_center
            .x
            .total_cmp(&right.screen_center.x)
            .then_with(|| left.screen_center.y.total_cmp(&right.screen_center.y))
            .then_with(|| left.depth.total_cmp(&right.depth))
            .then_with(|| left.identity.cmp(&right.identity))
    });
    if scratch.cues.is_empty() {
        clear_mesh_if_cues_were_present(&cue_mesh.0, meshes, scratch);
        return;
    }
    let Some(mut mesh) = meshes.get_mut(&cue_mesh.0) else {
        scratch.mesh_has_renderable_cues = false;
        return;
    };
    write_mesh(&mut mesh, &scratch.cues, -camera_forward);
    scratch.mesh_has_renderable_cues = true;
}

pub(super) fn clear_point_source_cues(
    cue_mesh: &Mesh3d,
    meshes: &mut Assets<Mesh>,
    scratch: &mut ScreenSpaceCueScratch,
) {
    clear_mesh_if_cues_were_present(&cue_mesh.0, meshes, scratch);
}

pub(super) fn reset_point_source_cues(scratch: &mut ScreenSpaceCueScratch) {
    scratch.cues.clear();
}

pub(super) fn world_half_size_for_pixels(
    depth: f32,
    tangent_half_fov: f32,
    diameter_px: f32,
    viewport_height: f32,
) -> f32 {
    depth * tangent_half_fov * diameter_px / viewport_height
}

pub(super) fn clip_to_screen(clip_position: Vec4, viewport: UVec2) -> Vec2 {
    let ndc = clip_position.truncate().truncate() / clip_position.w;
    Vec2::new(
        (ndc.x * 0.5 + 0.5) * viewport.x as f32,
        (0.5 - ndc.y * 0.5) * viewport.y as f32,
    )
}

pub(super) fn empty_cue_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    set_empty_cue_geometry(&mut mesh);
    mesh
}

fn set_empty_cue_geometry(mesh: &mut Mesh) {
    // Keep a valid mesh asset while no cues are visible; degenerate triangles emit no fragments.
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; 4]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
}

fn clear_mesh_if_cues_were_present(
    mesh_handle: &Handle<Mesh>,
    meshes: &mut Assets<Mesh>,
    scratch: &mut ScreenSpaceCueScratch,
) {
    if !scratch.mesh_has_renderable_cues {
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(mesh_handle) {
        set_empty_cue_geometry(&mut mesh);
    }
    scratch.mesh_has_renderable_cues = false;
}

fn write_mesh(mesh: &mut Mesh, cues: &[ScreenSpaceCue], normal: Vec3) {
    // Attribute edits do not refresh Bevy's mesh AABB; the entity opts out of frustum culling.
    let vertex_count = cues.len() * 4;
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    positions.clear();
    positions.reserve(vertex_count);
    for cue in cues {
        positions.extend(cue.corners.iter().map(|corner| corner.to_array()));
    }

    let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    else {
        return;
    };
    normals.clear();
    normals.reserve(vertex_count);
    normals.extend(std::iter::repeat_n(normal.to_array(), vertex_count));

    let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
    else {
        return;
    };
    uvs.clear();
    uvs.reserve(vertex_count);
    for _ in cues {
        uvs.extend([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
    }

    let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    else {
        return;
    };
    colors.clear();
    colors.reserve(vertex_count);
    for cue in cues {
        let color = cue.linear_color.extend(1.0).to_array();
        colors.extend([color; 4]);
    }

    let Some(Indices::U32(indices)) = mesh.indices_mut() else {
        return;
    };
    indices.clear();
    indices.reserve(cues.len().saturating_mul(6));
    for cue_index in 0..cues.len() {
        let base = (cue_index * 4) as u32;
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}
