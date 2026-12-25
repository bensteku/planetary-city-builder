use crate::universe::{HabitabilityScreenSettings, OrbitalFamilyScreen};

use super::super::heatmap::{green_color, red_color, yellow_color};

pub(super) fn heatmap_cell_colors(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
) -> Option<(Vec<usize>, Vec<[f32; 4]>)> {
    let side = usize::from(settings.cells_per_side);
    if side == 0 || family.cells.len() != side * side {
        return None;
    }

    let mut cell_indices = Vec::new();
    let mut colors = Vec::new();
    let cell_width_m = 2.0 * family.grid_half_extent_m / side as f64;
    for (index, cell) in family.cells.iter().enumerate() {
        let Some(flux) = cell
            .mean_flux_earth
            .filter(|value| value.is_finite() && *value >= 0.0)
        else {
            continue;
        };
        let cell_class = match (
            cell.stable_circular_reference_radius,
            cell.within_flux_range,
        ) {
            (true, true) => CellClass::Green,
            (true, false) => CellClass::Yellow,
            (false, true) => CellClass::Red,
            (false, false) => continue,
        };
        let x_index = index % side;
        let y_index = index / side;
        let corner_flux = [
            flux_at_grid_vertex(family, side, x_index, y_index),
            flux_at_grid_vertex(family, side, x_index + 1, y_index),
            flux_at_grid_vertex(family, side, x_index + 1, y_index + 1),
            flux_at_grid_vertex(family, side, x_index, y_index + 1),
        ];
        let center_radius_m = grid_cell_center_radius(family, side, x_index, y_index);
        let center_color = cell_center_color(
            cell_class,
            flux,
            center_radius_m,
            family,
            settings,
            cell_width_m,
        )?;
        let corner_radii = grid_vertex_radii(family, side, x_index, y_index);
        let quad_colors: [[f32; 4]; 4] = std::array::from_fn(|corner| {
            cell_corner_color(
                cell_class,
                corner_flux[corner],
                corner_radii[corner],
                family,
                settings,
                cell_width_m,
            )
            .unwrap_or(center_color)
        });
        cell_indices.push(index);
        colors.extend(quad_colors);
    }

    (!cell_indices.is_empty()).then_some((cell_indices, colors))
}

#[derive(Clone, Copy)]
enum CellClass {
    Green,
    Yellow,
    Red,
}

fn cell_center_color(
    cell_class: CellClass,
    flux: f64,
    radius_m: f64,
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    cell_width_m: f64,
) -> Option<[f32; 4]> {
    match cell_class {
        CellClass::Green => green_color(flux, settings),
        CellClass::Yellow => yellow_color(flux, settings),
        CellClass::Red => red_color(
            radius_m,
            family.stable_semi_major_axis_range_m,
            cell_width_m,
        ),
    }
}

fn cell_corner_color(
    cell_class: CellClass,
    corner_flux: Option<f64>,
    corner_radius_m: f64,
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    cell_width_m: f64,
) -> Option<[f32; 4]> {
    match cell_class {
        CellClass::Green => corner_flux.and_then(|flux| green_color(flux, settings)),
        CellClass::Yellow => corner_flux.and_then(|flux| yellow_color(flux, settings)),
        CellClass::Red => red_color(
            corner_radius_m,
            family.stable_semi_major_axis_range_m,
            cell_width_m,
        ),
    }
}

fn grid_cell_center_radius(family: &OrbitalFamilyScreen, side: usize, x: usize, y: usize) -> f64 {
    let cell_width_m = 2.0 * family.grid_half_extent_m / side as f64;
    let x_m = -family.grid_half_extent_m + (x as f64 + 0.5) * cell_width_m;
    let y_m = -family.grid_half_extent_m + (y as f64 + 0.5) * cell_width_m;
    x_m.hypot(y_m)
}

fn grid_vertex_radii(
    family: &OrbitalFamilyScreen,
    side: usize,
    cell_x: usize,
    cell_y: usize,
) -> [f64; 4] {
    let cell_width_m = 2.0 * family.grid_half_extent_m / side as f64;
    let left_m = -family.grid_half_extent_m + cell_x as f64 * cell_width_m;
    let right_m = left_m + cell_width_m;
    let bottom_m = -family.grid_half_extent_m + cell_y as f64 * cell_width_m;
    let top_m = bottom_m + cell_width_m;
    [
        left_m.hypot(bottom_m),
        right_m.hypot(bottom_m),
        right_m.hypot(top_m),
        left_m.hypot(top_m),
    ]
}

fn flux_at_grid_vertex(
    family: &OrbitalFamilyScreen,
    side: usize,
    vertex_x: usize,
    vertex_y: usize,
) -> Option<f64> {
    let center_x = vertex_x as f64 - 0.5;
    let center_y = vertex_y as f64 - 0.5;
    let left = center_x.floor() as isize;
    let bottom = center_y.floor() as isize;
    let x_fraction = center_x - left as f64;
    let y_fraction = center_y - bottom as f64;
    let samples = [
        (left, bottom, (1.0 - x_fraction) * (1.0 - y_fraction)),
        (left + 1, bottom, x_fraction * (1.0 - y_fraction)),
        (left + 1, bottom + 1, x_fraction * y_fraction),
        (left, bottom + 1, (1.0 - x_fraction) * y_fraction),
    ];
    let mut weighted_flux = 0.0;
    let mut total_weight = 0.0;
    for (x, y, weight) in samples {
        if weight <= 0.0 || x < 0 || y < 0 || x >= side as isize || y >= side as isize {
            continue;
        }
        let Some(cell) = family.cells.get(y as usize * side + x as usize) else {
            continue;
        };
        let Some(flux) = cell
            .mean_flux_earth
            .filter(|value| value.is_finite() && *value >= 0.0)
        else {
            continue;
        };
        weighted_flux += flux * weight;
        total_weight += weight;
    }
    (total_weight > 0.0).then_some(weighted_flux / total_weight)
}
