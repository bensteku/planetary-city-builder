use super::super::super::model::{HabitabilityScreenSettings, OrbitElements, OrbitalFamilyScreen};
use super::super::super::orbit::OrbitalPosition;

#[derive(Clone, Copy)]
struct PlaneAxis {
    x: f64,
    y: f64,
    z: f64,
}

pub(super) fn plane_offset(plane: Option<OrbitElements>, x_m: f64, y_m: f64) -> OrbitalPosition {
    let (x_axis, y_axis) = plane_axes(plane);
    // Dimensionless orbital-plane axes map local physical metres into system-reference metres.
    OrbitalPosition {
        x_m: x_axis.x * x_m + y_axis.x * y_m,
        y_m: x_axis.y * x_m + y_axis.y * y_m,
        z_m: x_axis.z * x_m + y_axis.z * y_m,
    }
}

pub(super) fn project_to_plane(
    plane: Option<OrbitElements>,
    position_m: OrbitalPosition,
) -> (f64, f64) {
    let (x_axis, y_axis) = plane_axes(plane);
    // Projection of physical system-reference metres onto unitless plane axes returns metres.
    (dot(position_m, x_axis), dot(position_m, y_axis))
}

pub(super) fn cell_index(
    screen: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    x_m: f64,
    y_m: f64,
) -> Option<usize> {
    let extent_m = screen.grid_half_extent_m;
    if !x_m.is_finite()
        || !y_m.is_finite()
        || x_m < -extent_m
        || y_m < -extent_m
        || x_m >= extent_m
        || y_m >= extent_m
    {
        return None;
    }
    let side = usize::from(settings.cells_per_side);
    let cell_width_m = (2.0 * extent_m) / f64::from(settings.cells_per_side);
    let ix = ((x_m + extent_m) / cell_width_m).floor() as usize;
    let iy = ((y_m + extent_m) / cell_width_m).floor() as usize;
    (ix < side && iy < side).then_some(iy * side + ix)
}

fn plane_axes(plane: Option<OrbitElements>) -> (PlaneAxis, PlaneAxis) {
    let (inclination_rad, ascending_node_rad) = plane
        .map(|orbit| (orbit.inclination_rad, orbit.longitude_ascending_node_rad))
        .unwrap_or((0.0, 0.0));
    let (sin_node, cos_node) = ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = inclination_rad.sin_cos();
    (
        PlaneAxis {
            x: cos_node,
            y: sin_node,
            z: 0.0,
        },
        PlaneAxis {
            x: -sin_node * cos_inclination,
            y: cos_node * cos_inclination,
            z: sin_inclination,
        },
    )
}

fn dot(position_m: OrbitalPosition, axis: PlaneAxis) -> f64 {
    position_m.x_m * axis.x + position_m.y_m * axis.y + position_m.z_m * axis.z
}
