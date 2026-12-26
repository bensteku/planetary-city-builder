use crate::universe::{HabitabilityScreenSettings, OrbitalFamilyScreen};

use super::super::heatmap::{green_color, red_color, yellow_color};
use super::PRESENTATION_CELLS_PER_SIDE;

pub(super) struct HeatmapGrid {
    pub vertex_colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

pub(super) fn heatmap_grid(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
) -> Option<HeatmapGrid> {
    let source_side = usize::from(settings.cells_per_side);
    let render_side = PRESENTATION_CELLS_PER_SIDE;
    if source_side == 0
        || family.cells.len() != source_side * source_side
        || !family.grid_half_extent_m.is_finite()
        || family.grid_half_extent_m <= 0.0
    {
        return None;
    }

    let extent_m = family.grid_half_extent_m;
    let render_cell_width_m = 2.0 * extent_m / render_side as f64;
    let mut vertex_colors = Vec::with_capacity((render_side + 1) * (render_side + 1));
    for y in 0..=render_side {
        let y_m = -extent_m + y as f64 * render_cell_width_m;
        for x in 0..=render_side {
            let x_m = -extent_m + x as f64 * render_cell_width_m;
            let flux = flux_at_position(family, source_side, x_m, y_m);
            vertex_colors.push(class_color(
                family,
                settings,
                flux,
                x_m.hypot(y_m),
                render_cell_width_m,
            ));
        }
    }

    let mut indices = Vec::new();
    for y in 0..render_side {
        let bottom_m = -extent_m + (y as f64 + 0.5) * render_cell_width_m;
        for x in 0..render_side {
            let left_m = -extent_m + (x as f64 + 0.5) * render_cell_width_m;
            let radius_m = left_m.hypot(bottom_m);
            let flux = flux_at_position(family, source_side, left_m, bottom_m);
            if !has_visible_class(family, settings, flux, radius_m) {
                continue;
            }

            let bottom_left = (y * (render_side + 1) + x) as u32;
            let bottom_right = bottom_left + 1;
            let top_left = bottom_left + (render_side + 1) as u32;
            let top_right = top_left + 1;
            indices.extend_from_slice(&[
                bottom_left,
                bottom_right,
                top_right,
                bottom_left,
                top_right,
                top_left,
            ]);
        }
    }

    (!indices.is_empty()).then_some(HeatmapGrid {
        vertex_colors,
        indices,
    })
}

fn class_color(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    flux: Option<f64>,
    radius_m: f64,
    render_cell_width_m: f64,
) -> [f32; 4] {
    let Some(flux) = flux else {
        return [0.0; 4];
    };
    if family.stable_semi_major_axis_range_m.contains(radius_m) {
        if settings.mean_flux_range_earth().contains(flux) {
            green_color(flux, settings).unwrap_or([0.0; 4])
        } else {
            yellow_color(flux, settings).unwrap_or([0.0; 4])
        }
    } else if settings.mean_flux_range_earth().contains(flux) {
        red_color(
            radius_m,
            family.stable_semi_major_axis_range_m,
            render_cell_width_m,
        )
        .unwrap_or([0.0; 4])
    } else {
        [0.0; 4]
    }
}

fn has_visible_class(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    flux: Option<f64>,
    radius_m: f64,
) -> bool {
    let Some(flux) = flux else {
        return false;
    };
    family.stable_semi_major_axis_range_m.contains(radius_m)
        || settings.mean_flux_range_earth().contains(flux)
}

fn flux_at_position(family: &OrbitalFamilyScreen, side: usize, x_m: f64, y_m: f64) -> Option<f64> {
    let cell_width_m = 2.0 * family.grid_half_extent_m / side as f64;
    let center_x = (x_m + family.grid_half_extent_m) / cell_width_m - 0.5;
    let center_y = (y_m + family.grid_half_extent_m) / cell_width_m - 0.5;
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
        let Some(flux) = family.cells[y as usize * side + x as usize]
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
