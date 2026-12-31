use super::{
    accretion_disk_setup::spawn_accretion_disk_proxy,
    appearance::{
        AccretionDiskMaterial, AccretionDiskVisualProfile, PulsarBeamMaterial, RingDisplayMaterial,
        RingDisplayUniform, RingMaterialExtension, STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS,
        SolarMappedMaterial, StarAtmosphereMaterial, StarSurfaceMaterial,
        maximum_planetary_inclination_rad, presentation_illumination_luminosity_w,
        pulsar_beam_material, solar_luminous_power_lm, surface_appearance,
    },
    central_object_render::{
        central_object_surface_materials, central_system_luminosity_w, spawn_star_atmosphere,
    },
    geometry::MinorBodyShapeMeshCache,
    interstellar_view::SYSTEM_WORLD_RENDER_LAYER,
    state::{
        PresentationBody, PresentationFrame, PresentationRing, PresentationState,
        PulsarBeamPresentation, PulsarBeamProxy, RenderProxy, RingPresentationTelemetry, RingProxy,
        SharedSphereMeshes, StarLight,
    },
};
use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, BodyRecord, GasGiantAppearanceSettings, OrbitalFrameRecord};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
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

    let stellar_luminosity_w = central_system_luminosity_w(bodies.iter().map(|(_, record)| record));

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
        let surface_materials = central_object_surface_materials(
            system_seed,
            record,
            appearance,
            maximum_planetary_inclination_rad,
            &mut *materials,
            &mut *star_materials,
        );
        let star_presentation = surface_materials.star_input;
        let neutron_star_presentation = (record.kind == BodyKind::NeutronStar)
            .then_some(surface_materials.central_input)
            .flatten();
        let neutron_star_pulsar_profile = surface_materials.pulsar_profile;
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
                        // The first update installs the transition-aware beam size and opacity.
                        Visibility::Hidden,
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
            .then_some(surface_materials.central_input)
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
                // Keep newly queued system content invisible until the per-frame proxy update
                // applies its view and transition reveal state.
                Visibility::Hidden,
            ))
            .id();
        if let Some(material) = &surface_materials.standard {
            commands
                .entity(proxy_entity)
                .insert(MeshMaterial3d(material.clone()));
        } else if let Some(material) = &surface_materials.star {
            commands
                .entity(proxy_entity)
                .insert(MeshMaterial3d(material.clone()));
        }
        let star_atmosphere = if let Some(input) = star_presentation {
            Some(spawn_star_atmosphere(
                commands,
                proxy_entity,
                record.id,
                sphere_meshes,
                input,
                star_atmosphere_materials,
                bevy::camera::visibility::RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER),
            ))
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
            material: surface_materials.standard,
            star_surface_material: surface_materials.star,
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
                surface_materials
                    .central_input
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
