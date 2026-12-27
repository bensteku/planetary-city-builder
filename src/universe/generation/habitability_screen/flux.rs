use super::super::super::model::{ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, SOLAR_LUMINOSITY_W};
use super::super::super::orbit::OrbitalPosition;
use super::phase::PhaseSnapshot;
use super::{FamilyCenter, HabitabilityScreenGenerationError, grid::PlaneProjection};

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
            let luminosity_w = match star.emitted_luminosity_w() {
                Some(luminosity_w) => luminosity_w,
                None if star.kind == BodyKind::BlackHole => 0.0,
                None => {
                    return Err(HabitabilityScreenGenerationError::InvalidStellarProperties(
                        star.id,
                    ));
                }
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

/// Returns a conservative family-plane radius beyond which no phase sample can reach the lower flux bound.
pub(super) fn outer_flux_bound_m(
    family_center: FamilyCenter,
    phase_samples: &[PhaseSnapshot],
    sources: &[StellarSource],
    minimum_flux_earth: f64,
) -> Result<Option<f64>, HabitabilityScreenGenerationError> {
    if minimum_flux_earth <= 0.0 || !minimum_flux_earth.is_finite() {
        return Ok(None);
    }

    let total_luminosity_w = sources
        .iter()
        .map(|source| source.luminosity_w)
        .sum::<f64>();
    if !total_luminosity_w.is_finite() || total_luminosity_w < 0.0 {
        return Ok(None);
    }

    let mut maximum_source_offset_m: f64 = 0.0;
    for sample in phase_samples {
        let center_m = sample
            .family_center(family_center)
            .ok_or(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy)?;
        if sample.stars.len() != sources.len() {
            return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
        }
        for star_m in &sample.stars {
            let dx_m = star_m.x_m - center_m.x_m;
            let dy_m = star_m.y_m - center_m.y_m;
            let dz_m = star_m.z_m - center_m.z_m;
            maximum_source_offset_m = maximum_source_offset_m.max(dx_m.hypot(dy_m).hypot(dz_m));
        }
    }

    // Earth-equivalent flux converts the summed stellar watts into a far-field radius in metres.
    let minimum_flux_w_m2 = EARTH_REFERENCE_FLUX_W_M2 * minimum_flux_earth;
    let far_field_radius_m =
        (total_luminosity_w / (4.0 * std::f64::consts::PI * minimum_flux_w_m2)).sqrt();
    let bound_m = maximum_source_offset_m + far_field_radius_m;
    Ok(bound_m.is_finite().then_some(bound_m))
}

#[cfg(test)]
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

/// Averages stellar flux over every point of a circular reference orbit and the stellar phases.
pub(super) fn mean_circular_orbit_flux_earth(
    family_center: FamilyCenter,
    plane: PlaneProjection,
    orbit_radius_m: f64,
    phase_samples: &[PhaseSnapshot],
    sources: &[StellarSource],
) -> Option<f64> {
    if !orbit_radius_m.is_finite()
        || orbit_radius_m < 0.0
        || phase_samples.is_empty()
        || sources.is_empty()
    {
        return None;
    }

    let mut mean_flux_w_m2 = 0.0;
    for (sample_index, sample) in phase_samples.iter().enumerate() {
        let center_m = sample.family_center(family_center)?;
        let mut sample_flux_w_m2 = 0.0;
        for (star_index, source) in sources.iter().enumerate() {
            let star_m = *sample.stars.get(star_index)?;
            let relative_m = OrbitalPosition {
                x_m: star_m.x_m - center_m.x_m,
                y_m: star_m.y_m - center_m.y_m,
                z_m: star_m.z_m - center_m.z_m,
            };
            let (in_plane_x_m, in_plane_y_m, normal_distance_m) = plane.coordinates(relative_m);
            let source_plane_radius_m = in_plane_x_m.hypot(in_plane_y_m);
            let normal_distance_squared_m2 = normal_distance_m * normal_distance_m;
            let near_distance_squared_m2 =
                (orbit_radius_m - source_plane_radius_m).powi(2) + normal_distance_squared_m2;
            let far_distance_squared_m2 =
                (orbit_radius_m + source_plane_radius_m).powi(2) + normal_distance_squared_m2;
            if !near_distance_squared_m2.is_finite()
                || !far_distance_squared_m2.is_finite()
                || near_distance_squared_m2 <= source.radius_m * source.radius_m
            {
                return None;
            }

            // The ring integral of inverse-square flux is the reciprocal square root of the
            // product of closest and farthest squared distances from the source to the orbit.
            let distance_product_m4 = near_distance_squared_m2 * far_distance_squared_m2;
            if !distance_product_m4.is_finite() {
                return None;
            }
            let inverse_square_denominator_m2 = distance_product_m4.sqrt();
            let flux_w_m2 =
                source.luminosity_w / (4.0 * std::f64::consts::PI * inverse_square_denominator_m2);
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
