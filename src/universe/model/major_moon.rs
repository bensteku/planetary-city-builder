use super::constants::MAX_MOONS_PER_PLANET;
use serde::{Deserialize, Serialize};

/// Generation provenance and mass accounting for one planet's major-moon population.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MajorMoonPopulationOutcome {
    pub occurrence_probability: f64,
    pub occurrence_passed: bool,
    pub mass_budget_fraction: f64,
    pub budget_kg: f64,
    pub generated_mass_kg: f64,
    pub unused_mass_kg: f64,
    pub generated_count: u8,
    pub stable_orbit_capacity: u8,
    pub stable_annulus_inner_m: Option<f64>,
    pub stable_annulus_outer_m: Option<f64>,
}

impl MajorMoonPopulationOutcome {
    pub fn is_valid(self) -> bool {
        let bounds_are_valid = match (self.stable_annulus_inner_m, self.stable_annulus_outer_m) {
            (Some(inner), Some(outer)) => {
                inner.is_finite() && outer.is_finite() && inner > 0.0 && outer > inner
            }
            (None, None) => self.stable_orbit_capacity == 0,
            _ => false,
        };
        let accounted_mass = self.generated_mass_kg + self.unused_mass_kg;
        self.occurrence_probability.is_finite()
            && (0.0..=1.0).contains(&self.occurrence_probability)
            && self.mass_budget_fraction.is_finite()
            && self.mass_budget_fraction >= 0.0
            && self.budget_kg.is_finite()
            && self.budget_kg >= 0.0
            && self.generated_mass_kg.is_finite()
            && self.generated_mass_kg >= 0.0
            && self.unused_mass_kg.is_finite()
            && self.unused_mass_kg >= 0.0
            && (accounted_mass - self.budget_kg).abs() <= self.budget_kg.max(1.0) * 1.0e-12
            && self.generated_count <= self.stable_orbit_capacity
            && self.stable_orbit_capacity <= MAX_MOONS_PER_PLANET
            && (self.occurrence_passed || self.budget_kg == 0.0)
            && bounds_are_valid
    }
}
