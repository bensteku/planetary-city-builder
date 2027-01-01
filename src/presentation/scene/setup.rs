use super::regeneration::StarPresentationAssets;
use super::{
    appearance::{RingDisplayMaterial, SolarMappedMaterial},
    black_hole_lensing::BlackHoleLensingSettings,
    doppler_shift::DopplerShiftSettings,
    geometry::{
        MinorBodyShapeMeshCache, SharedRingMesh, create_ring_mesh, create_sphere_lod_meshes,
    },
    gizmo_overlay,
    interstellar_view::{self, INTERSTELLAR_OVERLAY_RENDER_LAYER, SYSTEM_WORLD_RENDER_LAYER},
    screen_space_cues::spawn_screen_space_cue_mesh,
    starfield_layers,
    starfield_view::StarfieldViewConfig,
    state::{PresentationState, SelectionIndicator, SystemCamera},
    system_presentation::populate_presentation,
};
use crate::presentation::{DisplayScale, navigation::CameraPose};
use crate::universe::{BodyRecord, GeneratedSystemMetadata, OrbitalFrameRecord};
use bevy::camera::{Exposure, Hdr};
use bevy::prelude::*;
#[allow(clippy::too_many_arguments)]
pub(in crate::presentation::scene) fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    star_assets: StarPresentationAssets,
    mut ring_materials: ResMut<Assets<RingDisplayMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    frame_records: Query<(Entity, &OrbitalFrameRecord)>,
    metadata: Res<GeneratedSystemMetadata>,
    display_scale: Res<DisplayScale>,
    starfield_view: Option<Res<StarfieldViewConfig>>,
    mut presentation: ResMut<PresentationState>,
    mut minor_body_mesh_cache: ResMut<MinorBodyShapeMeshCache>,
) {
    let StarPresentationAssets {
        surface: mut star_materials,
        atmosphere: mut star_atmosphere_materials,
        pulsar_beams: mut pulsar_beam_materials,
        accretion_disks: mut accretion_disk_materials,
    } = star_assets;
    spawn_screen_space_cue_mesh(&mut commands, &mut meshes, &mut standard_materials);
    let sphere_meshes = create_sphere_lod_meshes(&mut meshes);
    let ring_mesh = create_ring_mesh(&mut meshes);
    commands.insert_resource(sphere_meshes.clone());
    commands.insert_resource(SharedRingMesh(ring_mesh.clone()));
    let bodies = body_records
        .iter()
        .map(|(entity, record)| (entity, record.clone()))
        .collect();
    let frames = frame_records
        .iter()
        .map(|(entity, record)| (entity, *record))
        .collect();
    populate_presentation(
        &mut commands,
        &sphere_meshes,
        &ring_mesh,
        &mut meshes,
        &mut minor_body_mesh_cache,
        bodies,
        frames,
        metadata.seed,
        *display_scale,
        metadata.resolved_config.gas_giant_appearance,
        &mut materials,
        &mut star_materials,
        &mut star_atmosphere_materials,
        &mut pulsar_beam_materials,
        &mut accretion_disk_materials,
        &mut ring_materials,
        &mut presentation,
    );

    let mut selection_ring = GizmoAsset::new();
    let ring_points: Vec<_> = (0..=64)
        .map(|step| {
            let angle = std::f32::consts::TAU * step as f32 / 64.0;
            Vec3::new(angle.cos(), angle.sin(), 0.0)
        })
        .collect();
    selection_ring.linestrip(ring_points, Color::srgb(1.0, 0.92, 0.25));
    let selection_ring_handle = gizmo_assets.add(selection_ring);
    let hidden_selection_handle = gizmo_assets.add(GizmoAsset::new());
    commands.spawn((
        SelectionIndicator {
            visible_handle: selection_ring_handle.clone(),
            hidden_handle: hidden_selection_handle,
        },
        Gizmo {
            handle: selection_ring_handle,
            line_config: GizmoLineConfig {
                width: 2.0,
                ..default()
            },
            depth_bias: -0.02,
        },
        bevy::camera::visibility::RenderLayers::layer(gizmo_overlay::SYSTEM_OVERLAY_LAYER)
            .with(INTERSTELLAR_OVERLAY_RENDER_LAYER),
        Transform::default(),
        Visibility::Hidden,
    ));
    interstellar_view::spawn_locked_system_indicator(&mut commands, &mut gizmo_assets);

    let camera_transform = CameraPose::overview_default().transform(bevy::math::DVec3::ZERO);
    let camera_projection = Projection::default();
    let camera_entity = commands
        .spawn((
            Camera3d::default(),
            Msaa::Sample4,
            Hdr,
            Exposure::SUNLIGHT,
            camera_transform,
            camera_projection.clone(),
            bevy::camera::visibility::RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER),
            BlackHoleLensingSettings::default(),
            DopplerShiftSettings::default(),
            SystemCamera,
        ))
        .id();
    gizmo_overlay::spawn_camera(&mut commands, &camera_projection, camera_transform);
    gizmo_overlay::spawn_occluded_annotation_camera(
        &mut commands,
        &camera_projection,
        camera_transform,
    );
    gizmo_overlay::spawn_transition_orbit_camera(
        &mut commands,
        &camera_projection,
        camera_transform,
    );
    if let Some(starfield_view) = starfield_view.as_deref() {
        starfield_layers::spawn_starfield_layers(
            &mut commands,
            &mut meshes,
            &mut standard_materials,
            camera_entity,
            camera_transform,
            starfield_view,
        );
    }
}
