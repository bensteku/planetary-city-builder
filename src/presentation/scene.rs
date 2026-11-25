use bevy::prelude::*;

use crate::universe::OrbitElements;
use crate::universe::{BodyId, BodyKind, BodyRecord, OrbitalPosition, SandboxClock};

use super::DisplayScale;

const ORBIT_LINE_SEGMENTS: usize = 64;

pub struct SystemScenePlugin;

impl Plugin for SystemScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SandboxClock>()
            .init_resource::<DisplayScale>()
            .init_resource::<PresentationState>()
            .add_systems(Startup, spawn_system_scene)
            .add_systems(
                Update,
                (advance_sandbox_clock, animate_system_scene).chain(),
            );
    }
}

#[derive(Component)]
struct RenderProxy {
    body_id: BodyId,
}

#[derive(Clone, Copy)]
struct PresentationBody {
    body_id: BodyId,
    kind: BodyKind,
    display_radius: f32,
    domain_entity: Entity,
    proxy_entity: Entity,
    orbit_path_entity: Option<Entity>,
    parent_index: Option<usize>,
}

#[derive(Resource, Default)]
struct PresentationState {
    bodies: Vec<PresentationBody>,
    display_positions: Vec<Vec3>,
}

fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
) {
    let sphere_mesh = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("valid icosphere"));
    let material_handles = BodyMaterials {
        star: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.65, 0.24),
            emissive: LinearRgba::rgb(4.0, 1.7, 0.45),
            ..default()
        }),
        rocky_planet: materials.add(Color::srgb(0.21, 0.48, 0.76)),
        gas_giant: materials.add(Color::srgb(0.78, 0.47, 0.25)),
        rocky_moon: materials.add(Color::srgb(0.57, 0.59, 0.63)),
        icy_moon: materials.add(Color::srgb(0.62, 0.82, 0.91)),
    };

    let mut records: Vec<_> = body_records
        .iter()
        .map(|(entity, record)| {
            (
                entity,
                record.id,
                record.parent,
                record.kind,
                record.radius_m,
                record.orbit,
            )
        })
        .collect();
    records.sort_by_key(|record| record.1);
    presentation.bodies.reserve(records.len());
    presentation.display_positions.reserve(records.len());

    for (domain_entity, body_id, parent_id, kind, radius_m, orbit) in records {
        let parent_index = parent_id.and_then(|parent| {
            presentation
                .bodies
                .iter()
                .position(|body| body.body_id == parent)
        });
        let display_radius = display_scale.map_body_radius(radius_m, kind);
        let parent_display_radius = parent_index
            .map(|index| presentation.bodies[index].display_radius)
            .unwrap_or(0.0);
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {body_id}")),
                RenderProxy { body_id },
                Mesh3d(sphere_mesh.clone()),
                MeshMaterial3d(material_handles.for_kind(kind).clone()),
                Transform::from_scale(Vec3::splat(display_radius)),
            ))
            .id();
        let orbit_path_entity = orbit.map(|orbit| {
            let points = orbit_path_points(
                orbit,
                *display_scale,
                kind,
                parent_display_radius,
                display_radius,
            );
            let mut path_asset = GizmoAsset::new();
            path_asset.linestrip(points, orbit_color(kind));
            let handle = gizmo_assets.add(path_asset);
            commands
                .spawn((
                    Gizmo {
                        handle,
                        line_config: GizmoLineConfig {
                            width: 1.5,
                            ..default()
                        },
                        depth_bias: -0.01,
                    },
                    Transform::default(),
                ))
                .id()
        });
        presentation.bodies.push(PresentationBody {
            body_id,
            kind,
            display_radius,
            domain_entity,
            proxy_entity,
            orbit_path_entity,
            parent_index,
        });
    }

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 0.0, 180.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.83, 0.62),
            intensity: 5_000_000.0,
            range: 128.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(Vec3::ZERO),
    ));
}

fn advance_sandbox_clock(time: Res<Time<Real>>, mut clock: ResMut<SandboxClock>) {
    if let Err(error) = clock.advance(time.delta_secs_f64()) {
        error!("sandbox clock failed to advance: {error}");
    }
}

fn animate_system_scene(
    clock: Res<SandboxClock>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut render_proxies: Query<(&RenderProxy, &mut Transform), Without<Gizmo>>,
    mut orbit_paths: Query<&mut Transform, With<Gizmo>>,
) {
    presentation.display_positions.clear();

    for index in 0..presentation.bodies.len() {
        let body_link = presentation.bodies[index];
        let parent_display_position = body_link
            .parent_index
            .and_then(|parent_index| presentation.display_positions.get(parent_index).copied())
            .unwrap_or(Vec3::ZERO);
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            presentation.display_positions.push(parent_display_position);
            continue;
        };

        let display_position =
            if let (Some(parent_index), Some(orbit)) = (body_link.parent_index, body.orbit) {
                let parent = presentation.bodies[parent_index];
                let Ok(parent_body) = body_records.get(parent.domain_entity) else {
                    presentation.display_positions.push(parent_display_position);
                    continue;
                };
                match orbit.position_at_seconds(
                    parent_body.mass_kg,
                    body.mass_kg,
                    clock.elapsed_seconds(),
                ) {
                    Ok(local_position_m) => {
                        parent_display_position
                            + display_scale.map_orbital_offset(
                                local_position_m,
                                body_link.kind,
                                parent.display_radius,
                                body_link.display_radius,
                            )
                    }
                    Err(error) => {
                        error!(
                            "could not evaluate orbit for {}: {error}",
                            body_link.body_id
                        );
                        parent_display_position
                    }
                }
            } else {
                Vec3::ZERO
            };
        presentation.display_positions.push(display_position);

        if let Ok((proxy, mut transform)) = render_proxies.get_mut(body_link.proxy_entity) {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            transform.translation = display_position;
        }

        if let Some(orbit_path_entity) = body_link.orbit_path_entity
            && let Ok(mut transform) = orbit_paths.get_mut(orbit_path_entity)
        {
            transform.translation = parent_display_position;
        }
    }
}

struct BodyMaterials {
    star: Handle<StandardMaterial>,
    rocky_planet: Handle<StandardMaterial>,
    gas_giant: Handle<StandardMaterial>,
    rocky_moon: Handle<StandardMaterial>,
    icy_moon: Handle<StandardMaterial>,
}

impl BodyMaterials {
    fn for_kind(&self, kind: BodyKind) -> &Handle<StandardMaterial> {
        match kind {
            BodyKind::Star => &self.star,
            BodyKind::RockyPlanet => &self.rocky_planet,
            BodyKind::GasGiant => &self.gas_giant,
            BodyKind::RockyMoon => &self.rocky_moon,
            BodyKind::IcyMoon => &self.icy_moon,
        }
    }
}

fn orbit_path_points(
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
) -> Vec<Vec3> {
    (0..=ORBIT_LINE_SEGMENTS)
        .map(|step| {
            let mean_anomaly = orbit.mean_anomaly_at_epoch_rad
                + std::f64::consts::TAU * step as f64 / ORBIT_LINE_SEGMENTS as f64;
            orbit
                .position_at_mean_anomaly(mean_anomaly)
                .unwrap_or(OrbitalPosition::ZERO)
        })
        .map(|position| {
            display_scale.map_orbital_offset(
                position,
                body_kind,
                parent_display_radius,
                body_display_radius,
            )
        })
        .collect()
}

fn orbit_color(kind: BodyKind) -> Color {
    match kind {
        BodyKind::RockyPlanet => Color::srgba(0.35, 0.63, 0.95, 0.7),
        BodyKind::GasGiant => Color::srgba(0.95, 0.65, 0.38, 0.72),
        BodyKind::RockyMoon | BodyKind::IcyMoon => Color::srgba(0.72, 0.78, 0.88, 0.58),
        BodyKind::Star => Color::WHITE,
    }
}
