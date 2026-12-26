use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::Mesh;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::universe::OrbitalFamilyScreen;

/// A shared two-triangle carrier. The material evaluates the field per fragment.
pub(super) fn create_carrier_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

/// Packs the authoritative mean-flux field into one unfilterable R32Float texture.
/// `-1` marks invalid flux; `-2` marks cells suppressed by a circumstellar sweep. The fragment
/// shader skips invalid samples and keeps suppressed cells transparent through interpolation.
pub(super) fn flux_grid_image(family: &OrbitalFamilyScreen, side: u16) -> Option<Image> {
    let side = usize::from(side);
    if side == 0 || family.cells.len() != side * side {
        return None;
    }

    let mut data = Vec::with_capacity(family.cells.len() * size_of::<f32>());
    for cell in &family.cells {
        let flux = if cell.suppressed_by_circumstellar_sweep {
            -2.0
        } else {
            cell.mean_flux_earth
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map_or(-1.0, |value| value.min(f64::from(f32::MAX)) as f32)
        };
        data.extend_from_slice(&flux.to_ne_bytes());
    }

    Some(Image::new(
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R32Float,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

#[cfg(test)]
mod tests {
    use bevy::mesh::{Indices, VertexAttributeValues};
    use bevy::prelude::Mesh;

    use super::{create_carrier_mesh, flux_grid_image};
    use crate::universe::{
        HabitabilityCell, OrbitalFamilyId, OrbitalFamilyScreen, SystemId, ValueRange,
    };

    fn test_family() -> OrbitalFamilyScreen {
        OrbitalFamilyScreen {
            id: OrbitalFamilyId::Circumstellar {
                host: crate::universe::BodyId::star(SystemId(9)),
            },
            plane_reference: None,
            stable_semi_major_axis_range_m: ValueRange::new(1.0, 5.0),
            grid_half_extent_m: 5.0,
            cells: [Some(0.25), Some(0.5), None, Some(2.0)]
                .into_iter()
                .map(|mean_flux_earth| HabitabilityCell {
                    mean_flux_earth,
                    stable_circular_reference_radius: false,
                    within_flux_range: false,
                    suppressed_by_circumstellar_sweep: false,
                })
                .collect(),
        }
    }

    #[test]
    fn display_carrier_is_a_single_flat_quad() {
        let mesh = create_carrier_mesh();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("carrier positions should be float triples");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("carrier UVs should be float pairs");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("carrier should use 32-bit triangle indices");
        };

        assert_eq!(positions.len(), 4);
        assert_eq!(uvs.len(), 4);
        assert_eq!(indices.len(), 6);
        assert!(positions.iter().all(|position| position[2] == 0.0));
    }

    #[test]
    fn flux_texture_preserves_row_order_and_marks_invalid_samples() {
        let image = flux_grid_image(&test_family(), 2).unwrap();
        assert_eq!(image.texture_descriptor.size.width, 2);
        assert_eq!(image.texture_descriptor.size.height, 2);
        assert_eq!(
            image.texture_descriptor.format,
            bevy::render::render_resource::TextureFormat::R32Float
        );
        let data = image.data.unwrap();
        let samples: Vec<_> = data
            .chunks_exact(size_of::<f32>())
            .map(|bytes| f32::from_ne_bytes(bytes.try_into().unwrap()))
            .collect();
        assert_eq!(samples, [0.25, 0.5, -1.0, 2.0]);
    }
}
