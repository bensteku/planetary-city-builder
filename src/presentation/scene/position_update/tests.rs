use super::*;
use crate::presentation::scene::{
    appearance::SurfaceAppearance,
    state::{PresentationBody, PresentationFrame},
    unresolved_visibility::UnresolvedMarkerEvaluationStatus,
};
use crate::universe::{
    BodyId, BodyRecord, OrbitElements, OrbitalFrameId, OrbitalFrameRecord, SpinState, SystemId,
};
#[test]
fn physical_render_coordinates_ignore_system_translation() {
    let origin = bevy::math::DVec3::new(9.0e16, -2.0e16, 5.0e15);
    let relative_position_m = bevy::math::DVec3::new(1.0e12, 2.0e11, -4.0e11);
    let system_translation = bevy::math::DVec3::new(4.0e16, -8.0e15, 2.0e15);
    let local = physical_position_to_local(origin + relative_position_m, origin);
    let translated_local = physical_position_to_local(
        origin + system_translation + relative_position_m,
        origin + system_translation,
    );

    assert!(local.abs_diff_eq(translated_local, 1.0e-5));
    assert!(local.abs_diff_eq(bevy::math::Vec3::new(100.0, 20.0, -40.0), 1.0e-5));
}

#[test]
fn scene_rebuild_evaluates_bodies_and_frames_at_the_preserved_clock_time() {
    let system_id = SystemId(12);
    let star_id = BodyId::star(system_id);
    let planet_id = BodyId::planet(system_id, 0);
    let root_frame_id = OrbitalFrameId {
        system: system_id,
        index: 0,
    };
    let orbiting_frame_id = OrbitalFrameId {
        system: system_id,
        index: 1,
    };
    let body_orbit = test_orbit(8.0e8, 0.002);
    let frame_orbit = test_orbit(1.2e9, 0.001);
    let star = test_body(star_id, BodyKind::Star, None, None, 1.0e30);
    let planet = test_body(
        planet_id,
        BodyKind::RockyPlanet,
        Some(star_id),
        Some(body_orbit),
        1.0e20,
    );
    let root_frame = test_frame(root_frame_id, None, None, 1.0e30);
    let orbiting_frame = test_frame(
        orbiting_frame_id,
        Some(root_frame_id),
        Some(frame_orbit),
        1.0e20,
    );
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<SandboxClock>()
        .insert_resource(DisplayScale::default())
        .insert_resource(NavigationState::default())
        .add_systems(Update, update_scene_positions);
    let star_entity = app.world_mut().spawn(star.clone()).id();
    let planet_entity = app.world_mut().spawn(planet.clone()).id();
    let root_frame_entity = app.world_mut().spawn(root_frame.clone()).id();
    let orbiting_frame_entity = app.world_mut().spawn(orbiting_frame.clone()).id();
    app.insert_resource(test_presentation_state(
        star_id,
        star_entity,
        planet_id,
        planet_entity,
        root_frame_id,
        root_frame_entity,
        orbiting_frame_id,
        orbiting_frame_entity,
    ));
    app.world_mut()
        .resource_mut::<SandboxClock>()
        .set_elapsed_seconds(0.0)
        .unwrap();
    app.update();
    let positions_at_epoch = {
        let presentation = app.world().resource::<PresentationState>();
        (
            presentation.physical_positions_m[1],
            presentation.frame_physical_positions_m[1],
        )
    };

    let activation_time_s = 1_234.0;
    app.world_mut()
        .resource_mut::<SandboxClock>()
        .set_elapsed_seconds(activation_time_s)
        .unwrap();
    // Recreate scene-owned presentation state while retaining the global clock resource.
    app.insert_resource(test_presentation_state(
        star_id,
        star_entity,
        planet_id,
        planet_entity,
        root_frame_id,
        root_frame_entity,
        orbiting_frame_id,
        orbiting_frame_entity,
    ));
    app.world_mut().resource_mut::<NavigationState>().mode = NavigationMode::Focused;
    app.update();

    let expected_body = body_orbit
        .position_at_seconds(star.mass_kg, planet.mass_kg, activation_time_s)
        .expect("body orbit is valid");
    let expected_frame = frame_orbit
        .position_at_seconds_with_total_mass(root_frame.mass_kg, activation_time_s)
        .expect("frame orbit is valid");
    let presentation = app.world().resource::<PresentationState>();
    assert_eq!(
        presentation.physical_positions_m[1],
        bevy::math::DVec3::new(expected_body.x_m, expected_body.y_m, expected_body.z_m)
    );
    assert_eq!(
        presentation.frame_physical_positions_m[1],
        bevy::math::DVec3::new(expected_frame.x_m, expected_frame.y_m, expected_frame.z_m)
    );
    assert_ne!(presentation.physical_positions_m[1], positions_at_epoch.0);
    assert_ne!(
        presentation.frame_physical_positions_m[1],
        positions_at_epoch.1
    );
    assert_eq!(
        app.world().resource::<SandboxClock>().elapsed_seconds(),
        activation_time_s
    );
}

fn test_orbit(semi_major_axis_m: f64, mean_motion_rad_s: f64) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m,
        eccentricity: 0.1,
        inclination_rad: 0.0,
        longitude_ascending_node_rad: 0.0,
        argument_of_periapsis_rad: 0.0,
        mean_anomaly_at_epoch_rad: 0.0,
        mean_motion_override_rad_s: Some(mean_motion_rad_s),
    }
}

fn test_body(
    id: BodyId,
    kind: BodyKind,
    parent: Option<BodyId>,
    orbit: Option<OrbitElements>,
    mass_kg: f64,
) -> BodyRecord {
    BodyRecord {
        id,
        name: id.to_string(),
        parent,
        parent_frame: None,
        kind,
        mass_kg,
        radius_m: 1.0e7,
        luminosity_w: (kind == BodyKind::Star).then_some(1.0e26),
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin: SpinState::default(),
        spin_is_override: false,
        accretion_disk: None,
        orbit,
        orbit_is_override: false,
        minor_body_shape: None,
        minor_moon_properties: None,
        ring_generation: None,
        major_moon_population: None,
    }
}

fn test_frame(
    id: OrbitalFrameId,
    parent_frame: Option<OrbitalFrameId>,
    orbit: Option<OrbitElements>,
    mass_kg: f64,
) -> OrbitalFrameRecord {
    OrbitalFrameRecord {
        id,
        parent_frame,
        mass_kg,
        relative_orbit: None,
        relative_orbit_is_override: false,
        orbit,
        orbit_is_override: false,
    }
}

#[allow(clippy::too_many_arguments)]
fn test_presentation_state(
    star_id: BodyId,
    star_entity: Entity,
    planet_id: BodyId,
    planet_entity: Entity,
    root_frame_id: OrbitalFrameId,
    root_frame_entity: Entity,
    orbiting_frame_id: OrbitalFrameId,
    orbiting_frame_entity: Entity,
) -> PresentationState {
    PresentationState {
        bodies: vec![
            test_presentation_body(star_id, BodyKind::Star, star_entity, None),
            test_presentation_body(planet_id, BodyKind::RockyPlanet, planet_entity, Some(0)),
        ],
        frames: vec![
            PresentationFrame {
                id: root_frame_id,
                domain_entity: root_frame_entity,
                parent_frame_index: None,
                orbit_clearance_scale: 1.0,
            },
            PresentationFrame {
                id: orbiting_frame_id,
                domain_entity: orbiting_frame_entity,
                parent_frame_index: Some(0),
                orbit_clearance_scale: 1.0,
            },
        ],
        ..default()
    }
}

fn test_presentation_body(
    body_id: BodyId,
    kind: BodyKind,
    entity: Entity,
    parent_index: Option<usize>,
) -> PresentationBody {
    PresentationBody {
        body_id,
        kind,
        presentation_radius: 1.0,
        local_orbit_bound: 0.0,
        local_orbit_display_scale: 1.0,
        orbit_clearance_scale: 1.0,
        presentation_orbit_scale_factor: 1.0,
        domain_entity: entity,
        proxy_entity: entity,
        parent_index,
        parent_frame_index: None,
        appearance: SurfaceAppearance::default(),
        interaction_envelope: None,
        lighting_gain: 1.0,
        stellar_illumination_visibility: 1.0,
        projected_diameter_px: 1.0,
        reflected_pixel_flux_estimate: 0.0,
        conservative_upper_bound_pixel_flux_estimate: 0.0,
        unresolved_marker_evaluation_status: UnresolvedMarkerEvaluationStatus::default(),
        detailed_star_evaluations: 0,
        stellar_point_cue_weight: 0.0,
        stellar_point_cue_linear_intensity: 0.0,
        stellar_camera_visibility: 0.0,
        stellar_mesh_emission_weight: 0.0,
        unresolved_marker_alpha: 0.0,
        material: None,
        star_surface_material: None,
        neutron_star_pulsar_profile: None,
        pulsar_beam: None,
        accretion_disk: None,
        star_atmosphere: None,
    }
}
