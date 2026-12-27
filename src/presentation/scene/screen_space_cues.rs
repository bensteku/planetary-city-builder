use super::stellar_eclipse::{
    CameraEclipseView, STAR_POINT_FADE_START_DIAMETER_PX, stellar_point_visibility_from_camera,
};
use super::{
    appearance::{
        SolarMappedMaterial, StarSurfaceMaterial, blackbody_color_srgb,
        brown_dwarf_spectrum_color_srgb, central_object_presentation_input,
        star_presentation_input,
    },
    navigation::vertical_fov,
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
    unresolved_visibility::is_inside_view_clip,
};
use crate::presentation::DisplayScale;
use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, GeneratedSystemMetadata, SOLAR_LUMINOSITY_W,
};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

pub(in crate::presentation) const STAR_POINT_FADE_END_DIAMETER_PX: f32 = 1.5;
const STAR_POINT_DISTANCE_ATTENUATION_EXPONENT: f64 = 0.125;
const STAR_POINT_INTENSITY_SCALE: f64 = 1.5;
const MIN_STAR_POINT_INTENSITY: f64 = 0.025;
const MAX_STAR_POINT_INTENSITY: f64 = 8.0;
/// Render-space reference distance equal to 1 AU under Physical scale; not a physical conversion
/// for Adaptive or Presentation coordinates.
const STAR_POINT_REFERENCE_DISTANCE_DISPLAY_UNITS: f64 =
    ASTRONOMICAL_UNIT_M / DisplayScale::METERS_PER_DISPLAY_UNIT;
pub(in crate::presentation) const STAR_POINT_CUE_DIAMETER_PX: f32 = 1.0;

#[derive(Component)]
pub(super) struct ScreenSpaceCueMesh;

#[derive(Clone, Copy)]
struct ScreenSpaceCue {
    corners: [Vec3; 4],
    screen_center: Vec2,
    depth: f32,
    body_index: usize,
    linear_color: Vec3,
}

#[derive(Default)]
pub(super) struct ScreenSpaceCueScratch {
    cues: Vec<ScreenSpaceCue>,
    mesh_has_renderable_cues: bool,
}

pub(super) fn spawn_screen_space_cue_mesh(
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
        Transform::IDENTITY,
        Visibility::Visible,
        NoFrustumCulling,
    ));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_screen_space_cues(
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    cue_mesh: Single<&Mesh3d, With<ScreenSpaceCueMesh>>,
    metadata: Res<GeneratedSystemMetadata>,
    body_records: Query<&BodyRecord>,
    mut presentation: ResMut<PresentationState>,
    mut solar_materials: ResMut<Assets<SolarMappedMaterial>>,
    mut star_materials: ResMut<Assets<StarSurfaceMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut scratch: Local<ScreenSpaceCueScratch>,
) {
    let (camera, camera_global_transform, projection) = *camera;
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let viewport_height = viewport.y as f32;
    scratch.cues.clear();
    for body in &mut presentation.bodies {
        body.stellar_point_cue_linear_intensity = 0.0;
        body.stellar_camera_visibility = 1.0;
    }
    if viewport.x == 0 || viewport.y == 0 {
        clear_mesh_if_cues_were_present(&cue_mesh.0, &mut meshes, &mut scratch);
        return;
    }

    let camera_transform = camera_global_transform.compute_transform();
    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let camera_right = camera_transform.rotation * Vec3::X;
    let camera_up = camera_transform.rotation * Vec3::Y;
    let camera_to_world = Mat4::from(camera_transform.compute_affine().inverse());
    let clip_from_world = camera.clip_from_view() * camera_to_world;
    let eclipse_view = CameraEclipseView {
        position: camera_position,
        forward: camera_forward,
        clip_from_world,
        viewport,
    };
    let tangent_half_fov = (vertical_fov(projection) * 0.5).tan();
    if !tangent_half_fov.is_finite() || tangent_half_fov <= 0.0 {
        clear_mesh_if_cues_were_present(&cue_mesh.0, &mut meshes, &mut scratch);
        return;
    }

    for body_index in 0..presentation.bodies.len() {
        let body = &presentation.bodies[body_index];
        let body_kind = body.kind;
        let domain_entity = body.domain_entity;
        let marker_alpha = body.unresolved_marker_alpha;
        let projected_diameter_px = body.projected_diameter_px;
        let stellar_point_cue_weight = body.stellar_point_cue_weight;
        let stellar_mesh_emission_weight = body.stellar_mesh_emission_weight;
        let star_surface_material = body.star_surface_material.clone();
        let appearance_color_srgb = body.appearance.base_color_srgb;
        let Some(&center) = presentation.display_positions.get(body_index) else {
            continue;
        };
        let Some(&body_radius) = presentation.display_radii.get(body_index) else {
            continue;
        };
        let depth = (center - camera_position).dot(camera_forward);
        if !depth.is_finite() || depth <= 0.0 || !body_radius.is_finite() || body_radius <= 0.0 {
            continue;
        }
        if !projected_diameter_px.is_finite() || projected_diameter_px <= 0.0 {
            continue;
        }
        let clip_center = clip_from_world * center.extend(1.0);
        if !is_inside_view_clip(clip_center) {
            continue;
        }

        let is_luminous_center = matches!(
            body_kind,
            BodyKind::Star | BodyKind::BrownDwarf | BodyKind::WhiteDwarf | BodyKind::NeutronStar
        );
        let (cue_weight, cue_intensity, cue_color, cue_diameter_px) = if is_luminous_center {
            let Ok(star_record) = body_records.get(domain_entity) else {
                continue;
            };
            let Some((luminosity_w, emission_color_srgb)) = point_source_cue_inputs(
                body_kind,
                metadata.seed,
                star_record,
            ) else {
                continue;
            };
            let display_distance = camera_position.distance(center);
            let eclipse_visibility = stellar_point_visibility_from_camera(
                body_index,
                clip_to_screen(clip_center, viewport),
                depth,
                &presentation,
                eclipse_view,
            );
            let visible_mesh_weight = stellar_mesh_emission_weight * eclipse_visibility;
            if let Some(material_handle) = star_surface_material
                && let Some(mut material) = star_materials.get_mut(&material_handle)
            {
                material.extension.params.lod.w = visible_mesh_weight;
            }
            if matches!(body_kind, BodyKind::BrownDwarf | BodyKind::NeutronStar)
                && let Some(material_handle) = presentation.bodies[body_index].material.clone()
                && let Some(mut material) = solar_materials.get_mut(&material_handle)
            {
                material.extension.params.illumination.z = visible_mesh_weight;
            }
            presentation.bodies[body_index].stellar_camera_visibility = eclipse_visibility;
            presentation.bodies[body_index].stellar_mesh_emission_weight = visible_mesh_weight;
            let intensity = stellar_point_cue_intensity(luminosity_w, display_distance)
                * eclipse_visibility;
            presentation.bodies[body_index].stellar_point_cue_linear_intensity = intensity;
            if stellar_point_cue_weight <= 0.0 || intensity <= 0.0 {
                continue;
            }
            (
                stellar_point_cue_weight,
                intensity,
                linear_color(emission_color_srgb),
                STAR_POINT_CUE_DIAMETER_PX,
            )
        } else {
            if !marker_alpha.is_finite() || marker_alpha <= 0.0 {
                continue;
            }
            (
                marker_alpha,
                1.0,
                linear_color(appearance_color_srgb),
                super::unresolved_visibility::UNRESOLVED_MARKER_DIAMETER_PX,
            )
        };

        let Some(to_camera) = (camera_position - center).try_normalize() else {
            continue;
        };
        let marker_center = center + to_camera * (body_radius * 1.05 + depth * 1.0e-5);
        let half_size_world =
            world_half_size_for_pixels(depth, tangent_half_fov, cue_diameter_px, viewport_height);
        if !half_size_world.is_finite() || half_size_world <= 0.0 {
            continue;
        }
        let screen_center = clip_to_screen(clip_center, viewport);
        let color = cue_color * (cue_weight * cue_intensity);
        if !screen_center.is_finite() || !color.is_finite() {
            continue;
        }
        scratch.cues.push(ScreenSpaceCue {
            corners: [
                marker_center - camera_right * half_size_world - camera_up * half_size_world,
                marker_center + camera_right * half_size_world - camera_up * half_size_world,
                marker_center + camera_right * half_size_world + camera_up * half_size_world,
                marker_center - camera_right * half_size_world + camera_up * half_size_world,
            ],
            screen_center,
            depth,
            body_index,
            linear_color: color,
        });
    }

    scratch.cues.sort_unstable_by(|left, right| {
        left.screen_center
            .x
            .total_cmp(&right.screen_center.x)
            .then_with(|| left.screen_center.y.total_cmp(&right.screen_center.y))
            .then_with(|| left.depth.total_cmp(&right.depth))
            .then_with(|| left.body_index.cmp(&right.body_index))
    });
    if scratch.cues.is_empty() {
        clear_mesh_if_cues_were_present(&cue_mesh.0, &mut meshes, &mut scratch);
        return;
    }
    let Some(mut mesh) = meshes.get_mut(&cue_mesh.0) else {
        scratch.mesh_has_renderable_cues = false;
        return;
    };
    write_mesh(&mut mesh, &scratch.cues, -camera_forward);
    scratch.mesh_has_renderable_cues = true;
}

fn point_source_cue_inputs(
    body_kind: BodyKind,
    system_seed: u64,
    body: &BodyRecord,
) -> Option<(f64, [f32; 3])> {
    match body_kind {
        BodyKind::Star => {
            let star = star_presentation_input(system_seed, body)?;
            Some((star.luminosity_w, star.blackbody_color_srgb))
        }
        BodyKind::BrownDwarf => {
            let central_object = central_object_presentation_input(system_seed, body)?;
            let luminosity_w = central_object.emitted_luminosity_w?;
            let temperature_k = central_object.effective_temperature_k?;
            Some((luminosity_w, brown_dwarf_spectrum_color_srgb(temperature_k)))
        }
        BodyKind::WhiteDwarf | BodyKind::NeutronStar => {
            let central_object = central_object_presentation_input(system_seed, body)?;
            let luminosity_w = central_object.emitted_luminosity_w?;
            let temperature_k = central_object.effective_temperature_k?;
            Some((luminosity_w, blackbody_color_srgb(temperature_k)))
        }
        _ => None,
    }
}

pub(super) fn stellar_emission_weights(projected_diameter_px: f32) -> (f32, f32) {
    if !projected_diameter_px.is_finite() {
        return (1.0, 0.0);
    }
    let mesh_weight = smoothstep01(
        (projected_diameter_px - STAR_POINT_FADE_START_DIAMETER_PX)
            / (STAR_POINT_FADE_END_DIAMETER_PX - STAR_POINT_FADE_START_DIAMETER_PX),
    );
    (mesh_weight, 1.0 - mesh_weight)
}

fn stellar_point_cue_intensity(luminosity_w: f64, view_distance_display_units: f32) -> f32 {
    if !luminosity_w.is_finite()
        || luminosity_w <= 0.0
        || !view_distance_display_units.is_finite()
        || view_distance_display_units <= 0.0
    {
        return 0.0;
    }
    // This is a render-space attenuation heuristic. It is not photometric flux outside Physical scale.
    let log_relative_intensity = (luminosity_w / SOLAR_LUMINOSITY_W).ln()
        + 2.0
            * (STAR_POINT_REFERENCE_DISTANCE_DISPLAY_UNITS.ln()
                - f64::from(view_distance_display_units).ln());
    let log_intensity = STAR_POINT_INTENSITY_SCALE.ln()
        + STAR_POINT_DISTANCE_ATTENUATION_EXPONENT * log_relative_intensity;
    log_intensity
        .clamp(MIN_STAR_POINT_INTENSITY.ln(), MAX_STAR_POINT_INTENSITY.ln())
        .exp() as f32
}

fn world_half_size_for_pixels(
    depth: f32,
    tangent_half_fov: f32,
    diameter_px: f32,
    viewport_height: f32,
) -> f32 {
    depth * tangent_half_fov * diameter_px / viewport_height
}

fn clip_to_screen(clip_position: Vec4, viewport: UVec2) -> Vec2 {
    let ndc = clip_position.truncate().truncate() / clip_position.w;
    Vec2::new(
        (ndc.x * 0.5 + 0.5) * viewport.x as f32,
        (0.5 - ndc.y * 0.5) * viewport.y as f32,
    )
}

fn linear_color(color_srgb: [f32; 3]) -> Vec3 {
    let color = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]).to_linear();
    Vec3::new(color.red, color.green, color.blue)
}

fn smoothstep01(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn empty_cue_mesh() -> Mesh {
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

#[cfg(test)]
mod tests {
    use super::{
        stellar_emission_weights, stellar_point_cue_intensity, world_half_size_for_pixels,
    };
    use crate::universe::SOLAR_LUMINOSITY_W;
    use bevy::{mesh::VertexAttributeValues, prelude::Mesh};

    #[test]
    fn stellar_mesh_and_point_emission_fade_complementarily() {
        assert_eq!(stellar_emission_weights(0.5), (0.0, 1.0));
        assert_eq!(stellar_emission_weights(1.5), (1.0, 0.0));
        let (mesh_weight, point_weight) = stellar_emission_weights(1.0);
        assert!((mesh_weight - 0.5).abs() < 1.0e-6);
        assert!((mesh_weight + point_weight - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn stellar_point_intensity_is_finite_distance_aware_and_clamped() {
        let near = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W, 15.0);
        let far = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W, 9_000_000.0);
        let bright = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W * 1.0e30, 15.0);
        assert!(near.is_finite() && far.is_finite() && bright.is_finite());
        assert!(near > far && far > 0.0);
        assert!(bright <= 8.0);
        assert_eq!(stellar_point_cue_intensity(f64::NAN, 1.0), 0.0);
    }

    #[test]
    fn screen_cue_half_extent_matches_requested_pixel_diameter() {
        let half_extent = world_half_size_for_pixels(100.0, 0.5, 1.0, 500.0);
        assert!((half_extent - 0.1).abs() < 1.0e-6);
    }

    #[test]
    fn empty_cue_mesh_has_vertices_but_only_degenerate_triangles() {
        let mesh = super::empty_cue_mesh();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("cue mesh must contain float3 positions");
        };
        assert_eq!(positions.len(), 4);
        assert!(positions.iter().all(|position| *position == positions[0]));
    }
}
