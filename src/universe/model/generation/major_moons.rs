use serde::{Deserialize, Serialize};

use super::config::ValueRange;

/// Profile-driven controls for the host-conditioned major-moon population law.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MajorMoonGenerationSettings {
    pub rocky_host_occurrence_probability: f64,
    pub gas_giant_host_occurrence_probability: f64,
    pub rocky_mass_budget_fraction: ValueRange,
    pub gas_giant_mass_budget_fraction: ValueRange,
    pub rocky_moon_mass_kg: ValueRange,
    pub gas_giant_moon_mass_kg: ValueRange,
    pub icy_moon_probability: f64,
    pub icy_density_kg_m3: ValueRange,
    pub rocky_density_kg_m3: ValueRange,
}

impl Default for MajorMoonGenerationSettings {
    fn default() -> Self {
        Self {
            rocky_host_occurrence_probability: 0.10,
            gas_giant_host_occurrence_probability: 0.90,
            rocky_mass_budget_fraction: ValueRange::new(5.0e-4, 2.0e-2),
            gas_giant_mass_budget_fraction: ValueRange::new(2.0e-5, 4.0e-4),
            rocky_moon_mass_kg: ValueRange::new(4.0e21, 8.0e22),
            gas_giant_moon_mass_kg: ValueRange::new(4.0e21, 1.5e23),
            icy_moon_probability: 0.4,
            icy_density_kg_m3: ValueRange::new(900.0, 2_500.0),
            rocky_density_kg_m3: ValueRange::new(3_000.0, 5_500.0),
        }
    }
}
