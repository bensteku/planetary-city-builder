use bevy::camera::visibility::NoFrustumCulling;
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

mod heatmap;
mod mesh;

use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{
    HabitabilityScreenFreshness, HabitabilityScreenRuntime, OrbitalFamilyId, OrbitalFamilyScreen,
};

use super::{PresentationState, UiOverlayState};
use mesh::{FamilyMeshAsset, create_family_mesh, mapped_cell_vertices};

#[derive(Resource, Default)]
pub(in crate::presentation) struct HabitabilityOverlayState {
    pub(in crate::presentation::scene) enabled: bool,
    built_grid_revision: Option<u64>,
    mapping_key: Option<MappingKey>,
    material: Option<Handle<StandardMaterial>>,
}

impl HabitabilityOverlayState {
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub(in crate::presentation::scene) fn toggle(&mut self) -> bool {
        self.enabled = !self.enabled;
        self.enabled
    }
}

#[derive(Component)]
pub(super) struct HabitabilityFamilyMesh {
    family_id: OrbitalFamilyId,
    mesh: Handle<Mesh>,
    cell_indices: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct MappingKey {
    mode: ScaleMode,
    blend: u32,
}

impl MappingKey {
    fn new(display_scale: &DisplayScale) -> Self {
        Self {
            mode: display_scale.mode(),
            blend: display_scale.blend().to_bits(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update_habitability_overlay(
    mut commands: Commands,
    screen_runtime: Res<HabitabilityScreenRuntime>,
    mut overlay: ResMut<HabitabilityOverlayState>,
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    ui_overlays: Res<UiOverlayState>,
    presentation: Res<PresentationState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut family_meshes: Query<(
        Entity,
        &HabitabilityFamilyMesh,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let screen = screen_runtime.screen();
    let mapping_key = MappingKey::new(&display_scale);
    let is_visible = overlay.enabled
        && ui_overlays.visible
        && navigation.mode == NavigationMode::Overview
        && screen_runtime.freshness() == HabitabilityScreenFreshness::Current;

    if overlay.built_grid_revision != Some(screen_runtime.grid_revision()) {
        for (entity, family_mesh, _, _) in &mut family_meshes {
            commands.entity(entity).despawn();
            meshes.remove(family_mesh.mesh.id());
        }
        let material = overlay
            .material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    unlit: true,
                    ..default()
                })
            })
            .clone();
        for family in &screen.families {
            let Some(FamilyMeshAsset {
                handle: mesh,
                cell_indices,
            }) = create_family_mesh(family, screen.settings, &display_scale, &mut meshes)
            else {
                continue;
            };
            let transform = family_transform(
                family,
                &presentation,
                display_scale.adaptive_context_spacing_scale(),
            );
            commands.spawn((
                Name::new(format!("habitability overlay {:?}", family.id)),
                HabitabilityFamilyMesh {
                    family_id: family.id,
                    mesh: mesh.clone(),
                    cell_indices,
                },
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                transform.unwrap_or(Transform::IDENTITY),
                if is_visible && transform.is_some() {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                },
                NoFrustumCulling,
            ));
        }
        overlay.built_grid_revision = Some(screen_runtime.grid_revision());
        overlay.mapping_key = Some(mapping_key);
    } else if is_visible && overlay.mapping_key != Some(mapping_key) {
        for (_, family_mesh, _, _) in &mut family_meshes {
            let Some(family) = screen
                .families
                .iter()
                .find(|family| family.id == family_mesh.family_id)
            else {
                continue;
            };
            if let Some(mut mesh) = meshes.get_mut(&family_mesh.mesh) {
                let positions = mapped_cell_vertices(
                    family,
                    screen.settings,
                    &display_scale,
                    &family_mesh.cell_indices,
                );
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            }
        }
        overlay.mapping_key = Some(mapping_key);
    }

    for (_, family_mesh, mut transform, mut visibility) in &mut family_meshes {
        let updated = family_transform_by_id(
            family_mesh.family_id,
            screen,
            &presentation,
            display_scale.adaptive_context_spacing_scale(),
        );
        if let Some(updated) = updated {
            *transform = updated;
        }
        *visibility = if is_visible && updated.is_some() {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn family_transform(
    family: &OrbitalFamilyScreen,
    presentation: &PresentationState,
    context_spacing_scale: f32,
) -> Option<Transform> {
    let center = family_center_display(family.id, presentation)?;
    let rotation = family
        .plane_reference
        .map(|plane| {
            DQuat::from_rotation_z(plane.longitude_ascending_node_rad)
                * DQuat::from_rotation_x(plane.inclination_rad)
        })
        .unwrap_or(DQuat::IDENTITY);
    Some(Transform {
        translation: (center - presentation.render_frame.origin_display).as_vec3(),
        rotation: rotation.as_quat(),
        scale: Vec3::splat(context_spacing_scale),
    })
}

fn family_transform_by_id(
    id: OrbitalFamilyId,
    screen: &crate::universe::HabitabilityScreen,
    presentation: &PresentationState,
    context_spacing_scale: f32,
) -> Option<Transform> {
    let family = screen.families.iter().find(|family| family.id == id)?;
    family_transform(family, presentation, context_spacing_scale)
}

fn family_center_display(id: OrbitalFamilyId, presentation: &PresentationState) -> Option<DVec3> {
    match id {
        OrbitalFamilyId::Circumstellar { host } => {
            let index = presentation
                .bodies
                .iter()
                .position(|body| body.body_id == host)?;
            presentation.system_display_positions.get(index).copied()
        }
        OrbitalFamilyId::Circumbarycentric { frame } => {
            let index = presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == frame)?;
            presentation
                .frame_system_display_positions
                .get(index)
                .copied()
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::DVec3;
    use bevy::prelude::{Entity, Vec3};

    use super::{HabitabilityOverlayState, MappingKey, family_transform};
    use crate::presentation::{DisplayScale, scene::state::PresentationFrame};
    use crate::universe::{
        HabitabilityCell, OrbitalFamilyId, OrbitalFamilyScreen, OrbitalFrameId, SystemId,
        ValueRange,
    };

    #[test]
    fn toggle_switches_only_the_enabled_state() {
        let mut state = HabitabilityOverlayState::default();
        assert!(!state.is_enabled());
        assert!(state.toggle());
        assert!(state.is_enabled());
        assert!(!state.toggle());
        assert!(!state.is_enabled());
    }

    #[test]
    fn adaptive_context_spacing_scales_the_family_transform_without_rebuilding_its_mesh() {
        let frame_id = OrbitalFrameId {
            system: SystemId(12),
            index: 0,
        };
        let family = OrbitalFamilyScreen {
            id: OrbitalFamilyId::Circumbarycentric { frame: frame_id },
            plane_reference: None,
            stable_semi_major_axis_range_m: ValueRange::new(1.0, 2.0),
            grid_half_extent_m: 2.0,
            cells: vec![HabitabilityCell {
                mean_flux_earth: Some(1.0),
                stable_circular_reference_radius: true,
                within_flux_range: true,
            }],
        };
        let mut presentation = crate::presentation::scene::PresentationState::default();
        presentation.frames.push(PresentationFrame {
            id: frame_id,
            domain_entity: Entity::PLACEHOLDER,
            parent_frame_index: None,
            orbit_clearance_scale: 1.0,
        });
        presentation
            .frame_system_display_positions
            .push(DVec3::new(10.0, 20.0, 30.0));
        presentation.render_frame.origin_display = DVec3::new(1.0, 2.0, 3.0);

        let transform = family_transform(&family, &presentation, 2.5).unwrap();

        assert_eq!(transform.translation, Vec3::new(9.0, 18.0, 27.0));
        assert_eq!(transform.scale, Vec3::splat(2.5));
    }

    #[test]
    fn display_scale_changes_trigger_mapping_refresh_but_spacing_changes_do_not() {
        let mut scale = DisplayScale::default();
        let initial_key = MappingKey::new(&scale);
        scale.advance_adaptive_context_spacing_scale(1.0, 4.0);
        assert_ne!(scale.adaptive_context_spacing_scale(), 1.0);
        assert_eq!(MappingKey::new(&scale), initial_key);

        scale.set_mode(crate::presentation::ScaleMode::Presentation);
        assert_ne!(MappingKey::new(&scale), initial_key);
        scale.set_mode(crate::presentation::ScaleMode::Physical);
        assert_ne!(MappingKey::new(&scale), initial_key);
    }
}
