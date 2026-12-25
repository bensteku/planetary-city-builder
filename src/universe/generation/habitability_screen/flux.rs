use super::super::super::model::{ASTRONOMICAL_UNIT_M, BodyRecord, SOLAR_LUMINOSITY_W};
use super::super::super::orbit::OrbitalPosition;
use super::phase::PhaseSnapshot;
use super::{FamilyCenter, HabitabilityScreenGenerationError};

const EARTH_REFERENCE_FLUX_W_M2: f64 =
    SOLAR_LUMINOSITY_W / (4.0 * std::f64::consts::PI * ASTRONOMICAL_UNIT_M * ASTRONOMICAL_UNIT_M);

#[derive(Clone, Copy)]
pub(super) struct StellarSource {
    luminosity_w: f64,
    radius_m: f64,
}

pub(super) fn stellar_sources(
    stars: &[BodyRecord],
) -> Result<Vec<StellarSource>, HabitabilityScreenGenerationError> {
    stars
        .iter()
        .map(|star| {
            let Some(luminosity_w) = star.luminosity_w else {
                return Err(HabitabilityScreenGenerationError::InvalidStellarProperties(
                    star.id,
                ));
            };
            if !luminosity_w.is_finite()
                || luminosity_w < 0.0
                || !star.radius_m.is_finite()
                || star.radius_m <= 0.0
            {
                return Err(HabitabilityScreenGenerationError::InvalidStellarProperties(
                    star.id,
                ));
            }
            Ok(StellarSource {
                luminosity_w,
                radius_m: star.radius_m,
            })
        })
        .collect()
}

pub(super) fn mean_flux_earth(
    family_center: FamilyCenter,
    local_offset_m: OrbitalPosition,
    phase_samples: &[PhaseSnapshot],
    sources: &[StellarSource],
) -> Option<f64> {
    if phase_samples.is_empty() || sources.is_empty() {
        return None;
    }

    let mut mean_flux_w_m2 = 0.0;
    for (sample_index, sample) in phase_samples.iter().enumerate() {
        let center_m = sample.family_center(family_center)?;
        let cell_m = center_m + local_offset_m;
        let mut sample_flux_w_m2 = 0.0;
        for (star_index, source) in sources.iter().enumerate() {
            let star_m = *sample.stars.get(star_index)?;
            let dx_m = cell_m.x_m - star_m.x_m;
            let dy_m = cell_m.y_m - star_m.y_m;
            let dz_m = cell_m.z_m - star_m.z_m;
            let distance_m = dx_m.hypot(dy_m).hypot(dz_m);
            if !distance_m.is_finite() || distance_m <= source.radius_m {
                return None;
            }
            let distance_squared_m2 = distance_m * distance_m;
            let flux_w_m2 =
                source.luminosity_w / (4.0 * std::f64::consts::PI * distance_squared_m2);
            if !flux_w_m2.is_finite() || flux_w_m2 < 0.0 {
                return None;
            }
            sample_flux_w_m2 += flux_w_m2;
            if !sample_flux_w_m2.is_finite() {
                return None;
            }
        }
        let count = (sample_index + 1) as f64;
        mean_flux_w_m2 += (sample_flux_w_m2 - mean_flux_w_m2) / count;
        if !mean_flux_w_m2.is_finite() {
            return None;
        }
    }

    let mean_flux_earth = mean_flux_w_m2 / EARTH_REFERENCE_FLUX_W_M2;
    mean_flux_earth.is_finite().then_some(mean_flux_earth)
}
