mod class_temperature;
mod dwarf;
mod giant;

pub(super) use class_temperature::{class_temperature_bounds, class_type_for_temperature};
pub(super) use dwarf::{dwarf_mass_radius_at_temperature, dwarf_reference_mass_solar};
pub(super) use giant::{giant_radius_reference, giant_radius_support, giant_temperature_bounds};

fn interpolate(first: f64, second: f64, fraction: f64) -> f64 {
    first + (second - first) * fraction
}
