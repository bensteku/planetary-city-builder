use serde::{Deserialize, Serialize};

use super::config::{GenerationConfigError, ValueRange};
use super::validation::{validate_probability, validate_value_range};

/// Relative game-population weights for single-center system kinds.
///
/// These weights are normalized during config resolution. They are editorial
/// discovery rates, not an astrophysical population census.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StarLikeObjectWeights {
    pub star: f64,
    pub brown_dwarf: f64,
    pub white_dwarf: f64,
    pub neutron_star: f64,
    pub black_hole: f64,
}

impl Default for StarLikeObjectWeights {
    fn default() -> Self {
        Self {
            star: 90.0,
            brown_dwarf: 4.0,
            white_dwarf: 3.0,
            neutron_star: 2.0,
            black_hole: 1.0,
        }
    }
}

impl StarLikeObjectWeights {
    pub(super) fn normalized(self) -> Result<Self, GenerationConfigError> {
        let values = [
            self.star,
            self.brown_dwarf,
            self.white_dwarf,
            self.neutron_star,
            self.black_hole,
        ];
        let total = values.iter().sum::<f64>();
        if values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
            || !total.is_finite()
            || total <= 0.0
        {
            return Err(GenerationConfigError::InvalidStarLikeObjectWeights);
        }
        Ok(Self {
            star: self.star / total,
            brown_dwarf: self.brown_dwarf / total,
            white_dwarf: self.white_dwarf / total,
            neutron_star: self.neutron_star / total,
            black_hole: self.black_hole / total,
        })
    }
}

/// Physical sampling and clearance settings for generated accretion disks.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccretionDiskGenerationSettings {
    pub neutron_star_probability: f64,
    pub neutron_star_eddington_fraction: ValueRange,
    pub black_hole_eddington_fraction: ValueRange,
    pub neutron_star_outer_radius_m: ValueRange,
    pub black_hole_outer_radius_gravitational_radii: ValueRange,
    pub black_hole_ambient_capture_probability: f64,
    /// Multiplier on the physical disk outer edge before adding the generated planet radius.
    pub planet_clearance_multiplier: f64,
    /// Chance that a disk normal is sampled near the system reference-plane normal.
    pub system_plane_alignment_probability: f64,
    /// Maximum tilt for aligned disk-normal draws, in radians.
    pub system_plane_alignment_max_tilt_rad: f64,
}

impl Default for AccretionDiskGenerationSettings {
    fn default() -> Self {
        Self {
            neutron_star_probability: 0.5,
            neutron_star_eddington_fraction: ValueRange::new(1.0e-4, 1.0e-1),
            black_hole_eddington_fraction: ValueRange::new(1.0e-4, 1.0e-1),
            neutron_star_outer_radius_m: ValueRange::new(1.0e7, 4.0e9),
            black_hole_outer_radius_gravitational_radii: ValueRange::new(1.0e3, 1.0e5),
            black_hole_ambient_capture_probability: 0.5,
            planet_clearance_multiplier: 1.5,
            system_plane_alignment_probability: 0.75,
            system_plane_alignment_max_tilt_rad: 15.0_f64.to_radians(),
        }
    }
}

impl AccretionDiskGenerationSettings {
    pub(super) fn validate(self) -> Result<(), GenerationConfigError> {
        validate_probability("neutron-star accretion disk", self.neutron_star_probability)?;
        validate_probability(
            "black-hole ambient-capture disk source",
            self.black_hole_ambient_capture_probability,
        )?;
        for (name, range) in [
            (
                "neutron-star Eddington fraction",
                self.neutron_star_eddington_fraction,
            ),
            (
                "black-hole Eddington fraction",
                self.black_hole_eddington_fraction,
            ),
        ] {
            validate_value_range(name, range)?;
            if range.min < 1.0e-8 || range.max > 1.0 {
                return Err(GenerationConfigError::InvalidAccretionDiskSetting { name });
            }
        }
        validate_value_range(
            "neutron-star disk outer radius",
            self.neutron_star_outer_radius_m,
        )?;
        validate_value_range(
            "black-hole disk radius in gravitational radii",
            self.black_hole_outer_radius_gravitational_radii,
        )?;
        if self.neutron_star_outer_radius_m.min < 1.0e6
            || self.neutron_star_outer_radius_m.max > 1.0e12
            || self.black_hole_outer_radius_gravitational_radii.min < 10.0
            || self.black_hole_outer_radius_gravitational_radii.max > 1.0e9
        {
            return Err(GenerationConfigError::InvalidAccretionDiskSetting {
                name: "disk outer radius support",
            });
        }
        if !self.planet_clearance_multiplier.is_finite()
            || !(1.0..=10.0).contains(&self.planet_clearance_multiplier)
        {
            return Err(GenerationConfigError::InvalidAccretionDiskSetting {
                name: "planet clearance multiplier",
            });
        }
        validate_probability(
            "accretion-disk system-plane alignment",
            self.system_plane_alignment_probability,
        )?;
        if !self.system_plane_alignment_max_tilt_rad.is_finite()
            || !(0.0..=std::f64::consts::FRAC_PI_2)
                .contains(&self.system_plane_alignment_max_tilt_rad)
        {
            return Err(GenerationConfigError::InvalidAccretionDiskSetting {
                name: "system-plane alignment maximum tilt",
            });
        }
        Ok(())
    }
}
