use super::accretion_disk_setup::spawn_accretion_disk_proxy;
use super::regeneration::StarPresentationAssets;
use super::{
    appearance::{
        AccretionDiskMaterial, AccretionDiskVisualProfile, NeutronStarPulsarProfile,
        PulsarBeamMaterial, RingDisplayMaterial, RingDisplayUniform, RingMaterialExtension,
        STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS, SolarMappedLighting, SolarMappedMaterial,
        SolarMappedUniform, StarAtmosphereMaterial, StarPresentationInput, StarSurfaceMaterial,
        body_material_for_kind, central_object_presentation_input,
        maximum_planetary_inclination_rad, neutron_star_surface_material,
        presentation_illumination_luminosity_w, pulsar_beam_material, solar_luminous_power_lm,
        star_atmosphere_material, star_chromosphere_material, star_filament_material,
        star_large_scale_corona_material, star_presentation_input, star_surface_material,
        surface_appearance, white_dwarf_star_surface_material,
    },
    black_hole_lensing::BlackHoleLensingSettings,
    geometry::{
        MinorBodyShapeMeshCache, STAR_FILAMENT_COUNT, STAR_JET_COUNT, STAR_PROMINENCE_LOOP_COUNT,
        STAR_STREAMER_FAN_COUNT, SharedRingMesh, create_ring_mesh, create_sphere_lod_meshes,
    },
    gizmo_overlay,
    screen_space_cues::spawn_screen_space_cue_mesh,
    starfield_layers,
    starfield_view::StarfieldViewConfig,
    state::{
        PresentationBody, PresentationFrame, PresentationRing, PresentationState,
        PulsarBeamPresentation, PulsarBeamProxy, RenderProxy, RingPresentationTelemetry, RingProxy,
        SelectionIndicator, SharedSphereMeshes, StarAtmospherePresentation, StarLight,
        SystemCamera,
    },
};
use crate::presentation::{DisplayScale, navigation::CameraPose};
use crate::universe::{
    BodyKind, BodyRecord, GasGiantAppearanceSettings, GeneratedSystemMetadata, OrbitalFrameRecord,
    SOLAR_LUMINOSITY_W,
};
use bevy::camera::visibility::NoFrustumCulling;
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
        bevy::camera::visibility::RenderLayers::layer(gizmo_overlay::SYSTEM_OVERLAY_LAYER),
        Transform::default(),
        Visibility::Hidden,
    ));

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
            bevy::camera::visibility::RenderLayers::layer(0),
            BlackHoleLensingSettings::default(),
            SystemCamera,
        ))
        .id();
    gizmo_overlay::spawn_camera(&mut commands, camera_entity, &camera_projection);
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

#[allow(clippy::too_many_arguments)]
pub(in crate::presentation::scene) fn populate_presentation(
    commands: &mut Commands,
    sphere_meshes: &SharedSphereMeshes,
    ring_mesh: &Handle<Mesh>,
    meshes: &mut Assets<Mesh>,
    minor_body_mesh_cache: &mut MinorBodyShapeMeshCache,
    mut bodies: Vec<(Entity, BodyRecord)>,
    mut frames: Vec<(Entity, OrbitalFrameRecord)>,
    system_seed: u64,
    display_scale: DisplayScale,
    gas_giant_appearance: GasGiantAppearanceSettings,
    materials: &mut Assets<SolarMappedMaterial>,
    star_materials: &mut Assets<StarSurfaceMaterial>,
    star_atmosphere_materials: &mut Assets<StarAtmosphereMaterial>,
    pulsar_beam_materials: &mut Assets<PulsarBeamMaterial>,
    accretion_disk_materials: &mut Assets<AccretionDiskMaterial>,
    ring_materials: &mut Assets<RingDisplayMaterial>,
    presentation: &mut PresentationState,
) {
    *presentation = PresentationState::default();
    bodies.sort_by_key(|(_, record)| record.id);
    frames.sort_by_key(|(_, record)| record.id);
    let maximum_planetary_inclination_rad =
        maximum_planetary_inclination_rad(bodies.iter().map(|(_, record)| record));
    let frame_count = frames.len();

    for (domain_entity, frame) in frames {
        let parent_frame_index = frame.parent_frame.and_then(|parent_id| {
            presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == parent_id)
        });
        presentation.frames.push(PresentationFrame {
            id: frame.id,
            domain_entity,
            parent_frame_index,
            orbit_clearance_scale: 1.0,
        });
    }
    presentation.bodies.reserve(bodies.len());
    presentation.rings.reserve(bodies.len());
    presentation.display_positions.reserve(bodies.len());
    presentation.system_display_positions.reserve(bodies.len());
    presentation.display_radii.reserve(bodies.len());
    presentation.physical_positions_m.reserve(bodies.len());
    presentation.orbit_bounds.reserve(bodies.len());
    presentation.frame_display_positions.reserve(frame_count);
    presentation
        .frame_system_display_positions
        .reserve(frame_count);
    presentation.frame_physical_positions_m.reserve(frame_count);
    presentation.frame_orbit_bounds.reserve(frame_count);
    presentation
        .layout_children
        .reserve(bodies.len() + frame_count);
    presentation.body_layout_extents.resize(bodies.len(), 0.0);
    presentation.frame_layout_extents.resize(frame_count, 0.0);

    let stellar_luminosity_w = bodies
        .iter()
        .filter(|(_, record)| record.kind.is_system_center())
        .filter_map(|(_, record)| {
            if record.kind == BodyKind::Star {
                Some(record.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W))
            } else {
                record.emitted_luminosity_w()
            }
        })
        .sum();

    for (domain_entity, record) in &bodies {
        let domain_entity = *domain_entity;
        let parent_index = record.parent.and_then(|parent_id| {
            presentation
                .bodies
                .iter()
                .position(|candidate| candidate.body_id == parent_id)
        });
        let parent_frame_index = record.parent_frame.and_then(|parent_id| {
            presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == parent_id)
        });
        let presentation_radius =
            display_scale.map_body_radius_blended(record.radius_m, record.kind, 0.0);
        let appearance = surface_appearance(
            system_seed,
            record,
            stellar_luminosity_w,
            gas_giant_appearance,
        );
        let star_presentation: Option<StarPresentationInput> =
            star_presentation_input(system_seed, record);
        let white_dwarf_presentation = (record.kind == BodyKind::WhiteDwarf)
            .then(|| central_object_presentation_input(system_seed, record))
            .flatten();
        let neutron_star_presentation = (record.kind == BodyKind::NeutronStar)
            .then(|| central_object_presentation_input(system_seed, record))
            .flatten();
        let neutron_star_pulsar_profile = neutron_star_presentation.map(|input| {
            NeutronStarPulsarProfile::from_seed(
                input.profile_seed,
                maximum_planetary_inclination_rad,
            )
        });
        let star_surface_material = star_presentation
            .map(star_surface_material)
            .or_else(|| white_dwarf_presentation.map(white_dwarf_star_surface_material))
            .or_else(|| {
                neutron_star_presentation
                    .zip(neutron_star_pulsar_profile)
                    .map(|(input, profile)| neutron_star_surface_material(input, profile))
            })
            .map(|material| star_materials.add(material));
        let material = if star_surface_material.is_some() {
            None
        } else {
            Some(materials.add(SolarMappedMaterial {
                base: body_material_for_kind(record.kind, appearance),
                extension: SolarMappedLighting {
                    params: SolarMappedUniform::from_appearance(appearance),
                },
            }))
        };
        let pulsar_beam = neutron_star_presentation
            .zip(neutron_star_pulsar_profile)
            .map(|(input, profile)| {
                let length = profile.beam_length_display_units(0.0, presentation_radius);
                let beam_material = pulsar_beam_materials.add(pulsar_beam_material(
                    profile,
                    input.profile_seed,
                    0.0,
                    length,
                    presentation_radius,
                ));
                let proxy_entity = commands
                    .spawn((
                        Name::new(format!("pulsar beams for {}", record.id)),
                        PulsarBeamProxy { body_id: record.id },
                        Mesh3d(sphere_meshes.pulsar_beam_topology.clone()),
                        MeshMaterial3d(beam_material.clone()),
                        Transform::default(),
                        Visibility::Visible,
                        // Vertex-shader geometry reaches far beyond the shared mesh's CPU AABB.
                        NoFrustumCulling,
                    ))
                    .id();
                PulsarBeamPresentation {
                    proxy_entity,
                    material: beam_material,
                }
            });
        let accretion_disk = record
            .accretion_disk
            .is_some()
            .then(|| central_object_presentation_input(system_seed, record))
            .flatten()
            .and_then(AccretionDiskVisualProfile::from_central_object)
            .map(|profile| {
                spawn_accretion_disk_proxy(
                    commands,
                    sphere_meshes.accretion_disk_topology.clone(),
                    accretion_disk_materials,
                    record.id,
                    profile,
                )
            });
        let minor_shape = (record.kind == BodyKind::MinorMoon)
            .then_some(record.minor_body_shape)
            .flatten();
        let minor_mesh_levels = minor_shape
            .and_then(|descriptor| minor_body_mesh_cache.get_or_create(descriptor, meshes));
        let interaction_envelope = minor_shape
            .and_then(|descriptor| minor_body_mesh_cache.interaction_envelope(descriptor));
        let initial_mesh = minor_mesh_levels.as_ref().map_or_else(
            || sphere_meshes.levels[0].clone(),
            |levels| levels[0].clone(),
        );
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {}", record.id)),
                RenderProxy {
                    body_id: record.id,
                    mesh_lod_index: 0,
                },
                Mesh3d(initial_mesh),
                Transform::from_scale(Vec3::splat(presentation_radius)),
            ))
            .id();
        if let Some(material) = &material {
            commands
                .entity(proxy_entity)
                .insert(MeshMaterial3d(material.clone()));
        } else if let Some(material) = &star_surface_material {
            commands
                .entity(proxy_entity)
                .insert(MeshMaterial3d(material.clone()));
        }
        let star_atmosphere = if let Some(input) = star_presentation {
            let strand_material = star_atmosphere_materials.add(star_atmosphere_material(input));
            let chromosphere_material =
                star_atmosphere_materials.add(star_chromosphere_material(input));
            let filament_material = star_atmosphere_materials.add(star_filament_material(input));
            let corona_material =
                star_atmosphere_materials.add(star_large_scale_corona_material(input));
            commands.spawn((
                Name::new(format!("chromosphere proxy for {}", record.id)),
                Mesh3d(
                    sphere_meshes
                        .levels
                        .last()
                        .cloned()
                        .expect("sphere LOD meshes are nonempty"),
                ),
                MeshMaterial3d(chromosphere_material.clone()),
                Transform::default(),
                ChildOf(proxy_entity),
            ));
            commands.spawn((
                Name::new(format!("stellar atmosphere strands for {}", record.id)),
                Mesh3d(sphere_meshes.atmosphere_strand_topology.clone()),
                MeshMaterial3d(strand_material.clone()),
                Transform::default(),
                ChildOf(proxy_entity),
            ));
            commands.spawn((
                Name::new(format!("stellar filaments for {}", record.id)),
                Mesh3d(sphere_meshes.atmosphere_filament_topology.clone()),
                MeshMaterial3d(filament_material.clone()),
                Transform::default(),
                ChildOf(proxy_entity),
            ));
            commands.spawn((
                Name::new(format!("large-scale corona for {}", record.id)),
                Mesh3d(sphere_meshes.atmosphere_streamer_topology.clone()),
                MeshMaterial3d(corona_material.clone()),
                Transform::default(),
                ChildOf(proxy_entity),
            ));
            Some(StarAtmospherePresentation {
                strand_material,
                chromosphere_material,
                filament_material,
                corona_material,
                prominence_loop_count: STAR_PROMINENCE_LOOP_COUNT,
                jet_strand_count: STAR_JET_COUNT,
                filament_strand_count: STAR_FILAMENT_COUNT,
                streamer_fan_count: STAR_STREAMER_FAN_COUNT,
            })
        } else {
            None
        };

        presentation.bodies.push(PresentationBody {
            body_id: record.id,
            kind: record.kind,
            presentation_radius,
            local_orbit_bound: 0.0,
            local_orbit_display_scale: 1.0,
            orbit_clearance_scale: 1.0,
            presentation_orbit_scale_factor: 1.0,
            domain_entity,
            proxy_entity,
            parent_index,
            parent_frame_index,
            appearance,
            interaction_envelope,
            lighting_gain: 1.0,
            stellar_illumination_visibility: 1.0,
            projected_diameter_px: 0.0,
            reflected_pixel_flux_estimate: 0.0,
            conservative_upper_bound_pixel_flux_estimate: 0.0,
            unresolved_marker_evaluation_status: Default::default(),
            detailed_star_evaluations: 0,
            stellar_point_cue_weight: 0.0,
            stellar_point_cue_linear_intensity: 0.0,
            stellar_camera_visibility: 1.0,
            stellar_mesh_emission_weight: 1.0,
            unresolved_marker_alpha: 0.0,
            material,
            star_surface_material,
            neutron_star_pulsar_profile,
            pulsar_beam,
            accretion_disk,
            star_atmosphere,
        });
        if let Some(crate::universe::RingGenerationOutcome::Generated { profile, .. }) =
            &record.ring_generation
        {
            let ring_material = ring_materials.add(RingDisplayMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    perceptual_roughness: profile.roughness,
                    cull_mode: None,
                    ..default()
                },
                extension: RingMaterialExtension {
                    params: RingDisplayUniform::from_profile(profile),
                },
            });
            let proxy_entity = commands
                .spawn((
                    Name::new(format!("ring proxy for {}", record.id)),
                    RingProxy { body_id: record.id },
                    Mesh3d(ring_mesh.clone()),
                    MeshMaterial3d(ring_material.clone()),
                    Transform::default(),
                ))
                .id();
            presentation.rings.push(PresentationRing {
                body_id: record.id,
                body_index: presentation.bodies.len() - 1,
                domain_entity,
                proxy_entity,
                wake_body_indices: Vec::new(),
                material: ring_material,
                telemetry: RingPresentationTelemetry::default(),
            });
        }
        let light_luminosity_w = presentation_illumination_luminosity_w(record)
            .or_else(|| star_presentation.map(|input| input.luminosity_w));
        if let Some(luminosity_w) = light_luminosity_w
            && luminosity_w > 0.0
        {
            let light_color = if record.kind == BodyKind::Star {
                star_presentation.map_or(Color::WHITE, |input| input.scene_light_color())
            } else {
                central_object_presentation_input(system_seed, record)
                    .map_or(Color::WHITE, |input| input.scene_light_color())
            };
            commands.spawn((
                StarLight { body_id: record.id },
                PointLight {
                    color: light_color,
                    intensity: solar_luminous_power_lm(luminosity_w),
                    range: STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::default(),
            ));
        }
    }

    let (rings, presentation_bodies) = (&mut presentation.rings, &presentation.bodies);
    super::ring_wakes::collect_wake_candidates(rings, presentation_bodies);
}
