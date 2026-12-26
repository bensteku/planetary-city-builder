use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::{Assets, Handle, Mesh};

use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, HabitabilityScreenSettings, OrbitalFamilyScreen, OrbitalPosition};

mod colors;

use colors::heatmap_grid;

/// Display-only subdivision. The authoritative flux screen keeps its separate configured grid.
pub(super) const PRESENTATION_CELLS_PER_SIDE: usize = 512;

pub(super) struct FamilyMeshAsset {
    pub handle: Handle<Mesh>,
}

pub(super) fn create_family_mesh(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    display_scale: &DisplayScale,
    meshes: &mut Assets<Mesh>,
) -> Option<FamilyMeshAsset> {
    let heatmap = heatmap_grid(family, settings)?;
    let positions = mapped_grid_vertices(family, display_scale);
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, heatmap.vertex_colors);
    mesh.insert_indices(Indices::U32(heatmap.indices));
    Some(FamilyMeshAsset {
        handle: meshes.add(mesh),
    })
}

/// Maps the display grid's physical family-plane vertices to local display units.
/// The adaptive context-spacing multiplier is applied by the family entity transform.
pub(super) fn mapped_grid_vertices(
    family: &OrbitalFamilyScreen,
    display_scale: &DisplayScale,
) -> Vec<[f32; 3]> {
    let side = PRESENTATION_CELLS_PER_SIDE;
    let extent_m = family.grid_half_extent_m;
    if !extent_m.is_finite() || extent_m <= 0.0 {
        return Vec::new();
    }
    let cell_width_m = 2.0 * extent_m / side as f64;
    let mut vertices = Vec::with_capacity((side + 1) * (side + 1));
    for y in 0..=side {
        let y_m = -extent_m + y as f64 * cell_width_m;
        for x in 0..=side {
            let x_m = -extent_m + x as f64 * cell_width_m;
            let offset = display_scale.map_orbital_offset_blended(
                OrbitalPosition { x_m, y_m, z_m: 0.0 },
                BodyKind::RockyPlanet,
                0.0,
                0.0,
                display_scale.blend(),
            );
            vertices.push([offset.x, offset.y, 0.0]);
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use bevy::mesh::{Indices, VertexAttributeValues};
    use bevy::prelude::{Assets, Mesh};

    use super::*;
    use crate::presentation::ScaleMode;
    use crate::universe::{
        BodyId, CountRange, GenerationConfig, GenerationOverrides, HabitabilityCell,
        OrbitalFamilyId, SystemId, ValueRange, generate_system,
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
    fn display_mesh_upsamples_flux_and_keeps_smooth_colored_regions() {
        let family = test_family(8);
        let settings = HabitabilityScreenSettings {
            cells_per_side: 8,
            ..HabitabilityScreenSettings::default()
        };
        let mut meshes = Assets::<Mesh>::default();
        let family_mesh =
            create_family_mesh(&family, settings, &DisplayScale::default(), &mut meshes)
                .expect("visible flux or stability cells should produce geometry");
        let mesh = meshes.get(&family_mesh.handle).unwrap();
        let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap();
        let VertexAttributeValues::Float32x4(colors) = colors else {
            panic!("heatmap vertex colors should be RGBA floats");
        };
        let expected_vertices = (PRESENTATION_CELLS_PER_SIDE + 1).pow(2);
        assert_eq!(colors.len(), expected_vertices);
        assert_eq!(
            mapped_grid_vertices(&family, &DisplayScale::default()).len(),
            expected_vertices
        );
        assert!(colors.iter().any(|color| color[0] > color[1]));
        assert!(colors.iter().any(|color| color[1] > color[0]));
        assert!(colors.iter().any(|color| color[3] == 0.0));
        assert!(colors.windows(2).any(|pair| pair[0] != pair[1]));
        let Indices::U32(indices) = mesh.indices().unwrap() else {
            panic!("heatmap mesh should use 32-bit indices");
        };
        assert!(!indices.is_empty());
        assert!(
            indices
                .iter()
                .all(|index| (*index as usize) < expected_vertices)
        );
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
                if create_family_mesh(
                    family,
                    system.habitability_screen.settings,
                    &DisplayScale::default(),
                    &mut meshes,
                )
                .is_some()
                {
                    rendered_families += 1;
                }
            }

            assert!(
                rendered_families > 0,
                "{star_count}-star evaluation system produced no heatmap family meshes"
            );
        }
    }

    #[test]
    fn scale_mode_round_trips_keep_grid_positions_finite_and_reproducible() {
        let family = test_family(8);
        let mut scale = DisplayScale::default();
        let adaptive_start = mapped_grid_vertices(&family, &scale);

        scale.set_mode(ScaleMode::Presentation);
        let presentation = mapped_grid_vertices(&family, &scale);
        scale.set_mode(ScaleMode::Physical);
        scale.advance(1.0, 1.0, false);
        let physical = mapped_grid_vertices(&family, &scale);
        scale.set_mode(ScaleMode::Adaptive);
        scale.advance(100.0, 200.0, false);
        let adaptive_end = mapped_grid_vertices(&family, &scale);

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
