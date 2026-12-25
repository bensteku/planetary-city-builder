use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Handle, Mesh};

use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, HabitabilityScreenSettings, OrbitalFamilyScreen, OrbitalPosition};

mod colors;

use colors::heatmap_cell_colors;

pub(super) struct FamilyMeshAsset {
    pub handle: Handle<Mesh>,
    pub cell_indices: Vec<usize>,
}

pub(super) fn create_family_mesh(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    display_scale: &DisplayScale,
    meshes: &mut Assets<Mesh>,
) -> Option<FamilyMeshAsset> {
    let (cell_indices, colors) = heatmap_cell_colors(family, settings)?;
    let positions = mapped_cell_vertices(family, settings, display_scale, &cell_indices);
    if positions.is_empty() || positions.len() != colors.len() {
        return None;
    }

    let mut normals = Vec::with_capacity(positions.len());
    let mut indices = Vec::with_capacity(positions.len() / 4 * 6);
    for quad_start in (0..positions.len()).step_by(4) {
        normals.extend([[0.0, 0.0, 1.0]; 4]);
        let start = quad_start as u32;
        indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Some(FamilyMeshAsset {
        handle: meshes.add(mesh),
        cell_indices,
    })
}

/// Maps colored cell corners from physical family-plane metres to local display units.
/// The adaptive context-spacing multiplier is applied by the family entity transform.
pub(super) fn mapped_cell_vertices(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    display_scale: &DisplayScale,
    cell_indices: &[usize],
) -> Vec<[f32; 3]> {
    let side = usize::from(settings.cells_per_side);
    if side == 0 || !family.grid_half_extent_m.is_finite() || family.grid_half_extent_m <= 0.0 {
        return Vec::new();
    }
    let cell_width_m = 2.0 * family.grid_half_extent_m / side as f64;
    let mut vertices = Vec::with_capacity(cell_indices.len() * 4);
    for &index in cell_indices {
        let x_index = index % side;
        let y_index = index / side;
        if y_index >= side {
            continue;
        }
        let left_m = -family.grid_half_extent_m + x_index as f64 * cell_width_m;
        let right_m = left_m + cell_width_m;
        let bottom_m = -family.grid_half_extent_m + y_index as f64 * cell_width_m;
        let top_m = bottom_m + cell_width_m;
        for (x_m, y_m) in [
            (left_m, bottom_m),
            (right_m, bottom_m),
            (right_m, top_m),
            (left_m, top_m),
        ] {
            let offset = display_scale.map_orbital_offset_blended(
                OrbitalPosition { x_m, y_m, z_m: 0.0 },
                BodyKind::RockyPlanet,
                0.0,
                0.0,
                display_scale.blend(),
            );
            vertices.push([offset.x, offset.y, 0.001]);
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;
    use bevy::prelude::{Assets, Mesh};

    use super::*;
    use crate::presentation::ScaleMode;
    use crate::universe::{
        BodyId, CountRange, GenerationConfig, GenerationOverrides, HabitabilityCell,
        OrbitalFamilyId, OrbitalFamilyKind, SystemId, ValueRange, generate_system,
    };

    fn test_family(side: u16) -> OrbitalFamilyScreen {
        let side_usize = usize::from(side);
        let half_extent_m = 10.0;
        let cell_width_m = 2.0 * half_extent_m / f64::from(side);
        let stable_range_m = ValueRange::new(1.0, 5.0);
        OrbitalFamilyScreen {
            id: OrbitalFamilyId::Circumstellar {
                host: BodyId::star(SystemId(9)),
            },
            plane_reference: None,
            stable_semi_major_axis_range_m: stable_range_m,
            grid_half_extent_m: half_extent_m,
            cells: (0..side_usize * side_usize)
                .map(|index| {
                    let x = index % side_usize;
                    let y = index / side_usize;
                    let x_m = -half_extent_m + (x as f64 + 0.5) * cell_width_m;
                    let y_m = -half_extent_m + (y as f64 + 0.5) * cell_width_m;
                    let mean_flux_earth = 0.1 + (index % side_usize) as f64 * 0.3;
                    HabitabilityCell {
                        mean_flux_earth: Some(mean_flux_earth),
                        stable_circular_reference_radius: stable_range_m.contains(x_m.hypot(y_m)),
                        within_flux_range: (0.25..=1.5).contains(&mean_flux_earth),
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn mesh_contains_smooth_vertex_colors_and_marginal_flux_cells() {
        let family = test_family(8);
        let settings = HabitabilityScreenSettings {
            cells_per_side: 8,
            ..HabitabilityScreenSettings::default()
        };
        let mut meshes = Assets::<Mesh>::default();
        let family_mesh =
            create_family_mesh(&family, settings, &DisplayScale::default(), &mut meshes)
                .expect("flux-margin cells should produce geometry");
        let mesh = meshes.get(&family_mesh.handle).unwrap();
        let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap();
        let VertexAttributeValues::Float32x4(colors) = colors else {
            panic!("heatmap vertex colors should be RGBA floats");
        };

        let expected_cells = family
            .cells
            .iter()
            .filter(|cell| cell.stable_circular_reference_radius || cell.within_flux_range)
            .count();
        assert_eq!(family_mesh.cell_indices.len(), expected_cells);
        assert!(!family_mesh.cell_indices.contains(&0));
        assert!(family_mesh.cell_indices.contains(&4));
        assert!(family_mesh.cell_indices.contains(&(3 * 8 + 5)));
        assert!(family_mesh.cell_indices.contains(&(3 * 8 + 3)));
        assert_eq!(colors.len(), family_mesh.cell_indices.len() * 4);
        assert!(colors.iter().any(|color| color[0] > color[1]));
        assert!(colors.iter().any(|color| color[1] > color[0]));
        assert!(colors.windows(2).any(|pair| pair[0] != pair[1]));

        let red_vertex = family_mesh
            .cell_indices
            .iter()
            .position(|index| *index == 4)
            .unwrap()
            * 4;
        let yellow_vertex = family_mesh
            .cell_indices
            .iter()
            .position(|index| *index == 3 * 8 + 5)
            .unwrap()
            * 4;
        let green_vertex = family_mesh
            .cell_indices
            .iter()
            .position(|index| *index == 3 * 8 + 3)
            .unwrap()
            * 4;
        assert!(colors[red_vertex][0] > colors[red_vertex][1]);
        assert!(colors[yellow_vertex][1] > colors[red_vertex][1]);
        assert!(colors[green_vertex][1] > colors[green_vertex][0]);
    }

    #[test]
    fn generated_binary_and_triple_systems_have_renderable_family_heatmaps() {
        for (star_count, seed) in [(2, 453), (3, 1_225)] {
            let config = GenerationConfig {
                overrides: GenerationOverrides {
                    star_count: Some(CountRange::new(star_count, star_count)),
                    ..GenerationOverrides::default()
                },
                habitability_screen: HabitabilityScreenSettings {
                    cells_per_side: 32,
                    stellar_phase_samples: 8,
                    ..HabitabilityScreenSettings::default()
                },
                ..GenerationConfig::default()
            };
            let system = generate_system(SystemId(u64::from(star_count)), seed, &config).unwrap();
            let mut meshes = Assets::<Mesh>::default();
            let mut rendered_families = 0;
            for family in &system.habitability_screen.families {
                let Some(family_mesh) = create_family_mesh(
                    family,
                    system.habitability_screen.settings,
                    &DisplayScale::default(),
                    &mut meshes,
                ) else {
                    continue;
                };
                rendered_families += 1;
                if star_count == 2 && family.id.kind() == OrbitalFamilyKind::Circumbarycentric {
                    let red_cell_index = family.cells.iter().position(|cell| {
                        !cell.stable_circular_reference_radius && cell.within_flux_range
                    });
                    assert!(
                        red_cell_index
                            .is_some_and(|index| family_mesh.cell_indices.contains(&index)),
                        "binary fixture should render its flux-qualified unstable inner cells"
                    );
                }
            }

            assert!(
                rendered_families > 0,
                "{star_count}-star evaluation system produced no heatmap family meshes"
            );
        }
    }

    #[test]
    fn scale_mode_round_trips_keep_family_mesh_positions_finite_and_reproducible() {
        let family = test_family(8);
        let settings = HabitabilityScreenSettings {
            cells_per_side: 8,
            ..HabitabilityScreenSettings::default()
        };
        let indices: Vec<_> = (0..family.cells.len()).collect();
        let mut scale = DisplayScale::default();
        let adaptive_start = mapped_cell_vertices(&family, settings, &scale, &indices);

        scale.set_mode(ScaleMode::Presentation);
        let presentation = mapped_cell_vertices(&family, settings, &scale, &indices);
        scale.set_mode(ScaleMode::Physical);
        scale.advance(1.0, 1.0, false);
        let physical = mapped_cell_vertices(&family, settings, &scale, &indices);
        scale.set_mode(ScaleMode::Adaptive);
        scale.advance(100.0, 200.0, false);
        let adaptive_end = mapped_cell_vertices(&family, settings, &scale, &indices);

        assert_ne!(adaptive_start, presentation);
        assert_ne!(presentation, physical);
        assert_eq!(adaptive_start, adaptive_end);
        assert!(
            presentation
                .iter()
                .chain(&physical)
                .all(|position| position.iter().all(|value| value.is_finite()))
        );
    }
}
