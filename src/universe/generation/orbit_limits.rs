use super::super::model::OrbitElements;

pub(super) const STABLE_HILL_FRACTION: f64 = 0.3;
const FLUID_ROCHE_FACTOR: f64 = 2.44;

/// Approximate a body's Hill radius at orbital pericenter in meters.
pub(super) fn hill_radius_m(
    orbit: OrbitElements,
    orbiting_mass_kg: f64,
    perturbing_mass_kg: f64,
) -> Option<f64> {
    if !orbit.is_valid() {
        return None;
    }
    let pericenter_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
    let radius_m = pericenter_m * hill_radius_fraction(orbiting_mass_kg, perturbing_mass_kg)?;
    (radius_m.is_finite() && radius_m > 0.0).then_some(radius_m)
}

/// Dimensionless Hill-radius fraction at a given orbital distance.
pub(super) fn hill_radius_fraction(orbiting_mass_kg: f64, perturbing_mass_kg: f64) -> Option<f64> {
    if !orbiting_mass_kg.is_finite()
        || orbiting_mass_kg <= 0.0
        || !perturbing_mass_kg.is_finite()
        || perturbing_mass_kg <= 0.0
    {
        return None;
    }
    let fraction = (orbiting_mass_kg / (3.0 * perturbing_mass_kg)).cbrt();
    (fraction.is_finite() && fraction > 0.0).then_some(fraction)
}

/// Apply the shared conservative stable-orbit fraction to a Hill radius.
pub(super) fn stable_hill_outer_radius_m(hill_radius_m: f64) -> Option<f64> {
    let outer_radius_m = STABLE_HILL_FRACTION * hill_radius_m;
    (hill_radius_m.is_finite()
        && hill_radius_m > 0.0
        && outer_radius_m.is_finite()
        && outer_radius_m > 0.0)
        .then_some(outer_radius_m)
}

/// Fluid Roche estimate for material orbiting a spherical host.
pub(super) fn fluid_roche_radius_m(
    host_mass_kg: f64,
    host_radius_m: f64,
    orbiting_material_density_kg_m3: f64,
) -> Option<f64> {
    if !host_mass_kg.is_finite()
        || host_mass_kg <= 0.0
        || !host_radius_m.is_finite()
        || host_radius_m <= 0.0
        || !orbiting_material_density_kg_m3.is_finite()
        || orbiting_material_density_kg_m3 <= 0.0
    {
        return None;
    }
    let host_volume_m3 = (4.0 / 3.0) * std::f64::consts::PI * host_radius_m.powi(3);
    let host_density_kg_m3 = host_mass_kg / host_volume_m3;
    let radius_m = FLUID_ROCHE_FACTOR
        * host_radius_m
        * (host_density_kg_m3 / orbiting_material_density_kg_m3).cbrt();
    (host_density_kg_m3.is_finite()
        && host_density_kg_m3 > 0.0
        && radius_m.is_finite()
        && radius_m > 0.0)
        .then_some(radius_m)
}
