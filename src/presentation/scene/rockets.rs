use std::collections::{HashMap, HashSet};

use bevy::{camera::visibility::RenderLayers, math::DVec3, prelude::*};

use super::{
    colonies::collect_gravity_wells,
    gizmo_overlay::SystemOccludedGizmoConfig,
    interstellar_view::{InterstellarViewState, SYSTEM_WORLD_RENDER_LAYER},
    state::{PresentationState, UiOverlayState},
};
use crate::universe::{
    BodyRecord, ColonyNetworkState, GeneratedSystemMetadata, RocketFlightPhase, RocketId,
    RocketRecord, SandboxClock, predict_future_gravity_arc,
};

const PREDICTED_ARC_SAMPLES: usize = 28;

#[derive(Component)]
pub(super) struct RocketVisualRoot {
    rocket_id: RocketId,
}

#[derive(Component)]
pub(super) struct RocketPlumeMesh {
    rocket_id: RocketId,
}

#[derive(Resource)]
pub(super) struct RocketVisualAssets {
    hull_mesh: Handle<Mesh>,
    nose_mesh: Handle<Mesh>,
    fin_mesh: Handle<Mesh>,
    nozzle_mesh: Handle<Mesh>,
    plume_mesh: Handle<Mesh>,
    hull_material: Handle<StandardMaterial>,
    accent_material: Handle<StandardMaterial>,
    nozzle_material: Handle<StandardMaterial>,
    plume_material: Handle<StandardMaterial>,
}

impl RocketVisualAssets {
    fn get_or_init(
        commands: &mut Commands,
        existing: Option<&Self>,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        if let Some(assets) = existing {
            return Self {
                hull_mesh: assets.hull_mesh.clone(),
                nose_mesh: assets.nose_mesh.clone(),
                fin_mesh: assets.fin_mesh.clone(),
                nozzle_mesh: assets.nozzle_mesh.clone(),
                plume_mesh: assets.plume_mesh.clone(),
                hull_material: assets.hull_material.clone(),
                accent_material: assets.accent_material.clone(),
                nozzle_material: assets.nozzle_material.clone(),
                plume_material: assets.plume_material.clone(),
            };
        }
        let created = Self {
            hull_mesh: meshes.add(Cylinder::new(0.24, 1.55)),
            nose_mesh: meshes.add(Cone::new(0.24, 0.72)),
            fin_mesh: meshes.add(Cuboid::new(0.06, 0.56, 0.42)),
            nozzle_mesh: meshes.add(Cone::new(0.20, 0.34)),
            plume_mesh: meshes.add(Cone::new(0.22, 1.45)),
            hull_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.92, 0.93, 0.95),
                metallic: 0.45,
                perceptual_roughness: 0.28,
                emissive: LinearRgba::rgb(0.14, 0.14, 0.16),
                ..default()
            }),
            accent_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.95, 0.45, 0.14),
                metallic: 0.35,
                perceptual_roughness: 0.32,
                emissive: LinearRgba::rgb(0.55, 0.22, 0.05),
                ..default()
            }),
            nozzle_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.18, 0.19, 0.22),
                metallic: 0.85,
                perceptual_roughness: 0.35,
                ..default()
            }),
            plume_material: materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.72, 0.28),
                emissive: LinearRgba::rgb(6.5, 2.8, 0.65),
                unlit: true,
                ..default()
            }),
        };
        commands.insert_resource(Self {
            hull_mesh: created.hull_mesh.clone(),
            nose_mesh: created.nose_mesh.clone(),
            fin_mesh: created.fin_mesh.clone(),
            nozzle_mesh: created.nozzle_mesh.clone(),
            plume_mesh: created.plume_mesh.clone(),
            hull_material: created.hull_material.clone(),
            accent_material: created.accent_material.clone(),
            nozzle_material: created.nozzle_material.clone(),
            plume_material: created.plume_material.clone(),
        });
        created
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn synchronize_rocket_visuals(
    mut commands: Commands,
    time: Res<Time<Real>>,
    clock: Res<SandboxClock>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    ui_overlays: Res<UiOverlayState>,
    colony_network: Res<ColonyNetworkState>,
    body_records: Query<&BodyRecord>,
    existing_assets: Option<Res<RocketVisualAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(Entity, &RocketVisualRoot, &mut Transform, &mut Visibility)>,
    mut plumes: Query<(&RocketPlumeMesh, &mut Transform), Without<RocketVisualRoot>>,
    mut gizmos: Gizmos<SystemOccludedGizmoConfig>,
) {
    let visible_in_scene =
        !view_state.is_interstellar() && view_state.source_blend_progress().is_none();

    let active_rockets: Vec<_> = colony_network.rockets_in_system(metadata.id).collect();
    let active_ids: HashSet<RocketId> = active_rockets.iter().map(|r| r.id).collect();

    let mut existing_by_id: HashMap<RocketId, Entity> = HashMap::new();
    for (entity, root, _, mut vis) in &mut roots {
        if !active_ids.contains(&root.rocket_id) {
            commands.entity(entity).despawn();
            continue;
        }
        existing_by_id.insert(root.rocket_id, entity);
        if !visible_in_scene {
            *vis = Visibility::Hidden;
        }
    }

    if active_rockets.is_empty() {
        return;
    }

    let assets = RocketVisualAssets::get_or_init(
        &mut commands,
        existing_assets.as_deref(),
        &mut meshes,
        &mut materials,
    );
    let wells = collect_gravity_wells(&presentation, &body_records);
    let elapsed_sim = clock.elapsed_seconds();
    let real_t = time.elapsed_secs();
    let render_origin = presentation.render_frame.origin_display;
    let camera_pos = presentation.render_frame.camera_local_transform.translation;
    let render_layer = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER);
    let show_arcs = visible_in_scene && ui_overlays.mode.shows_orbit_indicators();

    let mut plume_scales: HashMap<RocketId, f32> = HashMap::with_capacity(active_rockets.len());

    for rocket in active_rockets {
        if !rocket.initialized {
            continue;
        }
        let world_pos = (DVec3::from_array(rocket.position) - render_origin).as_vec3();
        let vel = Vec3::new(
            rocket.velocity[0] as f32,
            rocket.velocity[1] as f32,
            rocket.velocity[2] as f32,
        );
        let thrust_vec = Vec3::new(
            rocket.thrust_accel[0] as f32,
            rocket.thrust_accel[1] as f32,
            rocket.thrust_accel[2] as f32,
        );
        let thrust_mag = thrust_vec.length();

        // Point nose along active thrust vector when burning (retrograde during braking,
        // gravity-turn pitch during injection), or along velocity when coasting ballistically!
        let heading = if thrust_mag > 0.08 {
            thrust_vec.normalize_or(Vec3::Y)
        } else {
            vel.normalize_or(Vec3::Y)
        };
        let rotation = Quat::from_rotation_arc(Vec3::Y, heading);

        let cam_dist = (world_pos - camera_pos).length().max(0.1);
        let rocket_scale = (cam_dist * 0.0085).clamp(0.025, 0.72);
        let target_transform = Transform {
            translation: world_pos,
            rotation,
            scale: Vec3::splat(rocket_scale),
        };

        let flicker = 0.86 + 0.24 * (real_t * 28.0 + rocket.id.0 as f32 * 1.7).sin();
        let normalized_thrust = (thrust_mag / 2.2).clamp(0.0, 1.35);
        let plume_thrust = if rocket.flight_phase == RocketFlightPhase::BallisticCoast {
            0.05
        } else {
            (0.25 + normalized_thrust * 0.95) * flicker
        };
        plume_scales.insert(rocket.id, plume_thrust);

        if let Some(&entity) = existing_by_id.get(&rocket.id) {
            if let Ok((_, _, mut transform, mut visibility)) = roots.get_mut(entity) {
                *transform = target_transform;
                *visibility = if visible_in_scene {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        } else {
            spawn_rocket_entity(
                &mut commands,
                rocket,
                target_transform,
                visible_in_scene,
                &assets,
                &render_layer,
            );
        }

        if show_arcs {
            draw_gravity_trajectory(
                &mut gizmos,
                rocket,
                &wells,
                elapsed_sim,
                render_origin,
                world_pos,
                rocket_scale,
            );
        }
    }

    for (plume, mut transform) in &mut plumes {
        if let Some(&thrust) = plume_scales.get(&plume.rocket_id) {
            transform.scale = Vec3::new(0.75 + thrust * 0.25, thrust, 0.75 + thrust * 0.25);
            transform.translation.y = -1.12 - 0.55 * thrust;
        }
    }
}

fn spawn_rocket_entity(
    commands: &mut Commands,
    rocket: &RocketRecord,
    transform: Transform,
    visible: bool,
    assets: &RocketVisualAssets,
    render_layer: &RenderLayers,
) {
    commands
        .spawn((
            Name::new(format!("Rocket #{} ({})", rocket.id.0, rocket.cargo_label)),
            RocketVisualRoot {
                rocket_id: rocket.id,
            },
            transform,
            if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
            render_layer.clone(),
        ))
        .with_children(|root| {
            root.spawn((
                Mesh3d(assets.hull_mesh.clone()),
                MeshMaterial3d(assets.hull_material.clone()),
                Transform::IDENTITY,
                render_layer.clone(),
            ));
            root.spawn((
                Mesh3d(assets.nose_mesh.clone()),
                MeshMaterial3d(assets.accent_material.clone()),
                Transform::from_xyz(0.0, 1.12, 0.0),
                render_layer.clone(),
            ));
            for i in 0..4 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_2;
                let dir = Vec3::new(angle.sin(), 0.0, angle.cos());
                root.spawn((
                    Mesh3d(assets.fin_mesh.clone()),
                    MeshMaterial3d(assets.accent_material.clone()),
                    Transform::from_translation(dir * 0.30 + Vec3::new(0.0, -0.52, 0.0))
                        .with_rotation(Quat::from_rotation_y(angle)),
                    render_layer.clone(),
                ));
            }
            root.spawn((
                Mesh3d(assets.nozzle_mesh.clone()),
                MeshMaterial3d(assets.nozzle_material.clone()),
                Transform::from_xyz(0.0, -0.92, 0.0),
                render_layer.clone(),
            ));
            root.spawn((
                RocketPlumeMesh {
                    rocket_id: rocket.id,
                },
                Mesh3d(assets.plume_mesh.clone()),
                MeshMaterial3d(assets.plume_material.clone()),
                Transform::from_xyz(0.0, -1.68, 0.0)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
                render_layer.clone(),
            ));
        });
}

fn draw_gravity_trajectory(
    gizmos: &mut Gizmos<SystemOccludedGizmoConfig>,
    rocket: &RocketRecord,
    wells: &[crate::universe::GravityWell],
    elapsed_sim: f64,
    render_origin: DVec3,
    rocket_pos: Vec3,
    rocket_scale: f32,
) {
    // Actual flown gravity-curved trail behind the rocket (telemetry green)
    let trail_color = Color::srgba(0.36, 0.88, 0.44, 0.74);
    for pair in rocket.trail.windows(2) {
        let a = (DVec3::from_array(pair[0]) - render_origin).as_vec3();
        let b = (DVec3::from_array(pair[1]) - render_origin).as_vec3();
        gizmos.line(a, b, trail_color);
    }
    if let Some(&last_trail) = rocket.trail.last() {
        let a = (DVec3::from_array(last_trail) - render_origin).as_vec3();
        gizmos.line(a, rocket_pos, trail_color);
    }

    // Live forward-integrated gravity trajectory ahead of the rocket (amber-orange)
    let predicted = predict_future_gravity_arc(rocket, wells, elapsed_sim, PREDICTED_ARC_SAMPLES);
    let future_color = Color::srgba(0.95, 0.50, 0.17, 0.42);
    for pair in predicted.windows(2) {
        let a = (pair[0] - render_origin).as_vec3();
        let b = (pair[1] - render_origin).as_vec3();
        gizmos.line(a, b, future_color);
    }

    // Subtle gravity pull vector tick + spacecraft tracking reticle
    let grav = Vec3::new(
        rocket.gravity_accel[0] as f32,
        rocket.gravity_accel[1] as f32,
        rocket.gravity_accel[2] as f32,
    );
    if grav.length_squared() > 1.0e-5 {
        let grav_dir = grav.normalize();
        gizmos.line(
            rocket_pos,
            rocket_pos + grav_dir * (rocket_scale * 2.2).max(0.14),
            Color::srgba(0.42, 0.76, 1.0, 0.55),
        );
    }

    let mark = (rocket_scale * 1.65).max(0.08);
    let reticle_color = Color::srgba(0.98, 0.72, 0.30, 0.85);
    gizmos.line(
        rocket_pos - Vec3::X * mark,
        rocket_pos + Vec3::X * mark,
        reticle_color,
    );
    gizmos.line(
        rocket_pos - Vec3::Y * mark,
        rocket_pos + Vec3::Y * mark,
        reticle_color,
    );
}
