use std::collections::{HashMap, HashSet};

use bevy::{camera::visibility::RenderLayers, math::DVec3, prelude::*};

use super::{
    interstellar_view::{InterstellarViewState, SYSTEM_WORLD_RENDER_LAYER},
    state::PresentationState,
};
use crate::universe::{
    BodyKind, BodyRecord, ColonyId, ColonyNetworkState, GeneratedSystemMetadata, GravityWell,
    SandboxClock,
};

#[derive(Component)]
pub(super) struct ColonyVisualRoot {
    colony_id: ColonyId,
}

#[derive(Resource)]
pub(super) struct ColonyVisualAssets {
    pad_mesh: Handle<Mesh>,
    dome_mesh: Handle<Mesh>,
    spire_mesh: Handle<Mesh>,
    beacon_mesh: Handle<Mesh>,
    pad_material: Handle<StandardMaterial>,
    dome_material: Handle<StandardMaterial>,
    spire_material: Handle<StandardMaterial>,
    beacon_material: Handle<StandardMaterial>,
}

impl ColonyVisualAssets {
    fn get_or_init(
        commands: &mut Commands,
        existing: Option<&Self>,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        if let Some(assets) = existing {
            return Self {
                pad_mesh: assets.pad_mesh.clone(),
                dome_mesh: assets.dome_mesh.clone(),
                spire_mesh: assets.spire_mesh.clone(),
                beacon_mesh: assets.beacon_mesh.clone(),
                pad_material: assets.pad_material.clone(),
                dome_material: assets.dome_material.clone(),
                spire_material: assets.spire_material.clone(),
                beacon_material: assets.beacon_material.clone(),
            };
        }
        let created = Self {
            pad_mesh: meshes.add(Cylinder::new(1.0, 0.22)),
            dome_mesh: meshes.add(Sphere::new(0.62)),
            spire_mesh: meshes.add(Cone::new(0.16, 1.35)),
            beacon_mesh: meshes.add(Sphere::new(0.14)),
            pad_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.22, 0.24, 0.28),
                metallic: 0.72,
                perceptual_roughness: 0.38,
                emissive: LinearRgba::rgb(0.08, 0.05, 0.02),
                ..default()
            }),
            dome_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.95, 0.80, 0.56),
                metallic: 0.15,
                perceptual_roughness: 0.22,
                emissive: LinearRgba::rgb(1.8, 0.92, 0.32),
                ..default()
            }),
            spire_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.82, 0.85, 0.90),
                metallic: 0.82,
                perceptual_roughness: 0.28,
                ..default()
            }),
            beacon_material: materials.add(StandardMaterial {
                base_color: Color::srgb(0.45, 0.95, 0.52),
                emissive: LinearRgba::rgb(1.2, 4.2, 1.6),
                unlit: true,
                ..default()
            }),
        };
        commands.insert_resource(Self {
            pad_mesh: created.pad_mesh.clone(),
            dome_mesh: created.dome_mesh.clone(),
            spire_mesh: created.spire_mesh.clone(),
            beacon_mesh: created.beacon_mesh.clone(),
            pad_material: created.pad_material.clone(),
            dome_material: created.dome_material.clone(),
            spire_material: created.spire_material.clone(),
            beacon_material: created.beacon_material.clone(),
        });
        created
    }
}

pub(super) fn collect_gravity_wells(
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Vec<GravityWell> {
    presentation
        .bodies
        .iter()
        .enumerate()
        .filter_map(|(index, body)| {
            if body.kind == BodyKind::MinorMoon {
                return None;
            }
            let record = body_records.get(body.domain_entity).ok()?;
            let position = *presentation.system_display_positions.get(index)?;
            let radius = *presentation.display_radii.get(index)? as f64;
            Some(GravityWell {
                body_id: body.body_id,
                kind: body.kind,
                position,
                mass_kg: record.mass_kg,
                radius,
            })
        })
        .collect()
}

pub(super) fn advance_colony_network(
    clock: Res<SandboxClock>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut colony_network: ResMut<ColonyNetworkState>,
) {
    let records: Vec<&BodyRecord> = presentation
        .bodies
        .iter()
        .filter_map(|body| body_records.get(body.domain_entity).ok())
        .collect();
    let wells = collect_gravity_wells(&presentation, &body_records);
    let elapsed = clock.elapsed_seconds();
    colony_network.ensure_system_seeded(metadata.id, metadata.seed, &records, elapsed);
    colony_network.advance_with_gravity(metadata.id, elapsed, &wells);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn synchronize_colony_visuals(
    mut commands: Commands,
    clock: Res<SandboxClock>,
    metadata: Res<GeneratedSystemMetadata>,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    colony_network: Res<ColonyNetworkState>,
    body_records: Query<&BodyRecord>,
    existing_assets: Option<Res<ColonyVisualAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut roots: Query<(Entity, &ColonyVisualRoot, &mut Transform, &mut Visibility)>,
) {
    let visible_in_scene =
        !view_state.is_interstellar() && view_state.source_blend_progress().is_none();

    let active_colonies: Vec<_> = colony_network.colonies_in_system(metadata.id).collect();
    let active_ids: HashSet<ColonyId> = active_colonies.iter().map(|c| c.id).collect();

    let mut existing_by_id: HashMap<ColonyId, Entity> = HashMap::new();
    for (entity, root, _, mut vis) in &mut roots {
        if !active_ids.contains(&root.colony_id) {
            commands.entity(entity).despawn();
            continue;
        }
        existing_by_id.insert(root.colony_id, entity);
        if !visible_in_scene {
            *vis = Visibility::Hidden;
        }
    }

    if active_colonies.is_empty() {
        return;
    }

    let assets = ColonyVisualAssets::get_or_init(
        &mut commands,
        existing_assets.as_deref(),
        &mut meshes,
        &mut materials,
    );
    let elapsed = clock.elapsed_seconds();
    let render_layer = RenderLayers::layer(SYSTEM_WORLD_RENDER_LAYER);

    for colony in active_colonies {
        let Some((body_index, body_link)) = presentation
            .bodies
            .iter()
            .enumerate()
            .find(|(_, b)| b.body_id == colony.body_id)
        else {
            continue;
        };
        let Some(&body_pos) = presentation.display_positions.get(body_index) else {
            continue;
        };
        let Some(&body_radius) = presentation.display_radii.get(body_index) else {
            continue;
        };
        let Ok(record) = body_records.get(body_link.domain_entity) else {
            continue;
        };

        let spin_quat = record
            .spin
            .orientation_at_seconds(elapsed)
            .unwrap_or(bevy::math::DQuat::IDENTITY);
        let local_normal = DVec3::from_array(colony.surface_normal_body_local)
            .try_normalize()
            .unwrap_or(DVec3::Y);
        let world_normal = (spin_quat * local_normal).as_vec3().normalize_or(Vec3::Y);
        let surface_pos = body_pos + world_normal * (body_radius * 1.004);
        let orientation = Quat::from_rotation_arc(Vec3::Y, world_normal);
        let tier_boost = 1.0 + (colony.tier.saturating_sub(1) as f32) * 0.24;
        let colony_scale = (body_radius * 0.14 * tier_boost).clamp(0.012, 0.34);
        let target_transform = Transform {
            translation: surface_pos,
            rotation: orientation,
            scale: Vec3::splat(colony_scale),
        };

        if let Some(&entity) = existing_by_id.get(&colony.id) {
            if let Ok((_, _, mut transform, mut visibility)) = roots.get_mut(entity) {
                *transform = target_transform;
                *visibility = if visible_in_scene {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        } else {
            commands
                .spawn((
                    Name::new(format!("Colony {}", colony.name)),
                    ColonyVisualRoot {
                        colony_id: colony.id,
                    },
                    target_transform,
                    if visible_in_scene {
                        Visibility::Visible
                    } else {
                        Visibility::Hidden
                    },
                    render_layer.clone(),
                ))
                .with_children(|root| {
                    // Industrial base platform
                    root.spawn((
                        Mesh3d(assets.pad_mesh.clone()),
                        MeshMaterial3d(assets.pad_material.clone()),
                        Transform::from_xyz(0.0, 0.10, 0.0),
                        render_layer.clone(),
                    ));
                    // Main glowing geodesic habitat dome
                    root.spawn((
                        Mesh3d(assets.dome_mesh.clone()),
                        MeshMaterial3d(assets.dome_material.clone()),
                        Transform::from_xyz(0.0, 0.34, 0.0).with_scale(Vec3::new(1.0, 0.72, 1.0)),
                        render_layer.clone(),
                    ));
                    // Secondary side domes
                    for (x, z) in [(0.74, 0.26), (-0.64, -0.34)] {
                        root.spawn((
                            Mesh3d(assets.dome_mesh.clone()),
                            MeshMaterial3d(assets.dome_material.clone()),
                            Transform::from_xyz(x, 0.24, z).with_scale(Vec3::new(0.55, 0.44, 0.55)),
                            render_layer.clone(),
                        ));
                    }
                    // Launch & comms spire
                    root.spawn((
                        Mesh3d(assets.spire_mesh.clone()),
                        MeshMaterial3d(assets.spire_material.clone()),
                        Transform::from_xyz(-0.46, 0.85, 0.44),
                        render_layer.clone(),
                    ));
                    // Glowing orbital rendezvous beacon at spire tip
                    root.spawn((
                        Mesh3d(assets.beacon_mesh.clone()),
                        MeshMaterial3d(assets.beacon_material.clone()),
                        Transform::from_xyz(-0.46, 1.62, 0.44),
                        render_layer.clone(),
                    ));
                });
        }
    }
}
