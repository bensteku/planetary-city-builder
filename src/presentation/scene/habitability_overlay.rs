use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::Image;
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

mod heatmap;
mod material;
mod mesh;
mod presentation_mapping;

pub(super) use material::HabitabilityOverlayMaterial;
use material::{HabitabilityOverlayUniform, material_for_family};
use mesh::{create_carrier_mesh, flux_grid_image};
use presentation_mapping::{MAX_LAYOUT_KNOTS, family_layout_knots};

use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{
    HabitabilityScreenFreshness, HabitabilityScreenRuntime, OrbitalFamilyId, OrbitalFamilyScreen,
};

use super::{PresentationState, UiOverlayState};

#[derive(Resource, Default)]
pub(in crate::presentation) struct HabitabilityOverlayState {
    pub(in crate::presentation::scene) enabled: bool,
    built_grid_revision: Option<u64>,
    mapping_key: Option<MappingKey>,
    carrier_mesh: Option<Handle<Mesh>>,
}

impl HabitabilityOverlayState {
    #[cfg(any(feature = "dev-control", test))]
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
    material: Handle<HabitabilityOverlayMaterial>,
    flux_grid: Handle<Image>,
    layout_knots: [bevy::math::Vec4; MAX_LAYOUT_KNOTS],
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
    body_records: Query<&crate::universe::BodyRecord>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<HabitabilityOverlayMaterial>>,
    mut family_meshes: Query<(
        Entity,
        &mut HabitabilityFamilyMesh,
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
            materials.remove(family_mesh.material.id());
            images.remove(family_mesh.flux_grid.id());
        }
        let carrier_mesh = overlay
            .carrier_mesh
            .get_or_insert_with(|| meshes.add(create_carrier_mesh()))
            .clone();
        for family in &screen.families {
            let Some(image) = flux_grid_image(family, screen.settings.cells_per_side) else {
                continue;
            };
            let flux_grid = images.add(image);
            let layout_knots =
                family_layout_knots(family, &presentation, &display_scale, &body_records);
            let material = materials.add(material_for_family(
                family,
                screen.settings,
                &display_scale,
                flux_grid.clone(),
                layout_knots,
            ));
            let transform = family_transform(
                family,
                &display_scale,
                &presentation,
                display_scale.adaptive_context_spacing_scale(),
                &layout_knots,
            );
            let visibility = if is_visible && transform.is_some() {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            commands.spawn((
                Name::new(format!("habitability overlay {:?}", family.id)),
                HabitabilityFamilyMesh {
                    family_id: family.id,
                    material: material.clone(),
                    flux_grid,
                    layout_knots,
                },
                Mesh3d(carrier_mesh.clone()),
                MeshMaterial3d(material),
                transform.unwrap_or(Transform::IDENTITY),
                visibility,
                NoFrustumCulling,
            ));
        }
        overlay.built_grid_revision = Some(screen_runtime.grid_revision());
        overlay.mapping_key = Some(mapping_key);
    } else if is_visible && overlay.mapping_key != Some(mapping_key) {
        for (_, mut family_mesh, _, _) in &mut family_meshes {
            let Some(family) = screen
                .families
                .iter()
                .find(|family| family.id == family_mesh.family_id)
            else {
                continue;
            };
            let layout_knots =
                family_layout_knots(family, &presentation, &display_scale, &body_records);
            family_mesh.layout_knots = layout_knots;
            if let Some(mut material) = materials.get_mut(&family_mesh.material) {
                let (mapping, mapping_curve, mapped_half_extent) =
                    HabitabilityOverlayUniform::mapping_for_family(
                        family,
                        &display_scale,
                        &layout_knots,
                    );
                material.extension.params.update_mapping(
                    mapping,
                    mapping_curve,
                    mapped_half_extent,
                    layout_knots,
                );
            }
        }
        overlay.mapping_key = Some(mapping_key);
    }

    for (_, family_mesh, mut transform, mut visibility) in &mut family_meshes {
        let updated_transform = screen
            .families
            .iter()
            .find(|family| family.id == family_mesh.family_id)
            .and_then(|family| {
                family_transform(
                    family,
                    &display_scale,
                    &presentation,
                    display_scale.adaptive_context_spacing_scale(),
                    &family_mesh.layout_knots,
                )
            });
        let should_be_visible = is_visible && updated_transform.is_some();
        if let Some(updated_transform) = updated_transform {
            *transform = updated_transform;
        }
        *visibility = if should_be_visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn family_transform(
    family: &OrbitalFamilyScreen,
    display_scale: &DisplayScale,
    presentation: &PresentationState,
    context_spacing_scale: f32,
    layout_knots: &[bevy::math::Vec4; MAX_LAYOUT_KNOTS],
) -> Option<Transform> {
    let center = family_center_display(family.id, presentation)?;
    let (_, _, mapped_half_extent) =
        HabitabilityOverlayUniform::mapping_for_family(family, display_scale, layout_knots);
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
        scale: Vec3::new(
            mapped_half_extent * context_spacing_scale,
            mapped_half_extent * context_spacing_scale,
            1.0,
        ),
    })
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

    use super::presentation_mapping::MAX_LAYOUT_KNOTS;
    use super::{
        HabitabilityOverlayState, HabitabilityOverlayUniform, MappingKey, family_transform,
    };
    use crate::presentation::{DisplayScale, ScaleMode, scene::state::PresentationFrame};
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
    fn mapped_quad_transform_scales_with_the_current_display_mapping() {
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

        let display_scale = DisplayScale::default();
        let layout_knots = [bevy::math::Vec4::ZERO; MAX_LAYOUT_KNOTS];
        let (_, _, half_extent) =
            HabitabilityOverlayUniform::mapping_for_family(&family, &display_scale, &layout_knots);
        let transform =
            family_transform(&family, &display_scale, &presentation, 2.5, &layout_knots).unwrap();

        assert_eq!(transform.translation, Vec3::new(9.0, 18.0, 27.0));
        assert_eq!(
            transform.scale,
            Vec3::new(half_extent * 2.5, half_extent * 2.5, 1.0)
        );
    }

    #[test]
    fn mapped_quad_half_width_matches_the_mapped_grid_axis_in_each_scale_mode() {
        let family = OrbitalFamilyScreen {
            id: OrbitalFamilyId::Circumbarycentric {
                frame: OrbitalFrameId {
                    system: SystemId(12),
                    index: 0,
                },
            },
            plane_reference: None,
            stable_semi_major_axis_range_m: ValueRange::new(1.0, 2.0),
            grid_half_extent_m: 2.0,
            cells: Vec::new(),
        };
        let layout_knots = [bevy::math::Vec4::ZERO; MAX_LAYOUT_KNOTS];
        for mode in [
            ScaleMode::Adaptive,
            ScaleMode::Presentation,
            ScaleMode::Physical,
        ] {
            let mut display_scale = DisplayScale::default();
            display_scale.set_mode(mode);
            display_scale.advance(10.0, 200.0, false);

            let (_, mapping_curve, mapped_half_extent) =
                HabitabilityOverlayUniform::mapping_for_family(
                    &family,
                    &display_scale,
                    &layout_knots,
                );
            let mapped_axis = display_scale.map_orbital_offset_blended(
                crate::universe::OrbitalPosition {
                    x_m: family.grid_half_extent_m,
                    y_m: 0.0,
                    z_m: 0.0,
                },
                crate::universe::BodyKind::RockyPlanet,
                0.0,
                0.0,
                display_scale.blend(),
            );
            let mapped_corner = display_scale.map_orbital_offset_blended(
                crate::universe::OrbitalPosition {
                    x_m: family.grid_half_extent_m,
                    y_m: family.grid_half_extent_m,
                    z_m: 0.0,
                },
                crate::universe::BodyKind::RockyPlanet,
                0.0,
                0.0,
                display_scale.blend(),
            );

            assert!((mapped_half_extent - mapped_axis.x.abs()).abs() < 1.0e-5);
            assert!((mapping_curve.w - mapped_corner.length()).abs() < 1.0e-5);
        }
    }

    #[test]
    fn display_scale_changes_trigger_material_mapping_refresh() {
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
