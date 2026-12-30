use crate::presentation::DisplayScale;
use crate::universe::{BodyRecord, RingGenerationOutcome};
use bevy::math::DVec3;

pub(super) const CLOSE_DETAIL_START_HOST_RADII: f64 = 0.45;
pub(super) const CLOSE_DETAIL_END_HOST_RADII: f64 = 2.25;
pub(super) const ACTIVE_WAKE_WEIGHT_EPSILON: f32 = 0.001;
pub(in crate::presentation) const COPLANAR_ORBIT_TOLERANCE_RAD: f64 = 0.1_f64.to_radians();
pub(in crate::presentation) const RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION: f64 = 1.0e-4;
/// A wake fades to zero as its rendered body/host/orbit mapping drifts 25% from physical scale.
pub(in crate::presentation) const PHYSICAL_SCALE_TOLERANCE: f64 = 0.25;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const SCALE_MEASUREMENT_ROUNDOFF: f64 = f32::EPSILON as f64 * 8.0;

pub(super) fn generated_ring_profile(
    body: &BodyRecord,
) -> Option<&crate::universe::RingSystemProfile> {
    match body.ring_generation.as_ref()? {
        RingGenerationOutcome::Generated { profile, .. } => Some(profile),
        RingGenerationOutcome::NoOccurrence { .. }
        | RingGenerationOutcome::NoStableRegion { .. } => None,
    }
}

pub(super) fn orbit_intersects_ring(
    orbit: crate::universe::OrbitElements,
    inner_radius_m: f64,
    outer_radius_m: f64,
) -> bool {
    let periapsis_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
    let apoapsis_m = orbit.semi_major_axis_m * (1.0 + orbit.eccentricity);
    periapsis_m <= outer_radius_m && apoapsis_m >= inner_radius_m
}

pub(super) fn orbit_plane_normal(orbit: crate::universe::OrbitElements) -> DVec3 {
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    DVec3::new(
        sin_node * sin_inclination,
        -cos_node * sin_inclination,
        cos_inclination,
    )
    .normalize_or_zero()
}

pub(super) fn coplanar_dot_floor() -> f64 {
    COPLANAR_ORBIT_TOLERANCE_RAD.cos()
}

pub(super) fn smoothstep01_f64(value: f64) -> f64 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

pub(super) fn physical_scale_wake_weight(scale_deviation: f64) -> f64 {
    if !scale_deviation.is_finite() || scale_deviation < 0.0 {
        return 0.0;
    }
    1.0 - smoothstep01_f64(scale_deviation / PHYSICAL_SCALE_TOLERANCE)
}

pub(super) fn ring_plane_distance_weight(
    distance_m: f64,
    contact_half_extent_m: f64,
    support_radius_m: f64,
) -> f64 {
    if !distance_m.is_finite()
        || !contact_half_extent_m.is_finite()
        || !support_radius_m.is_finite()
        || distance_m < 0.0
        || contact_half_extent_m < 0.0
        || support_radius_m < 0.0
    {
        return 0.0;
    }
    if distance_m <= contact_half_extent_m {
        return 1.0;
    }
    let fade_range_m = support_radius_m - contact_half_extent_m;
    if fade_range_m <= 0.0 || distance_m >= support_radius_m {
        return 0.0;
    }
    1.0 - smoothstep01_f64((distance_m - contact_half_extent_m) / fade_range_m)
}

/// Dimensionless display-radius / physical-radius ratio; physical radius is converted to display units first.
pub(super) fn physical_radius_scale_factor(display_radius: f32, physical_radius_m: f64) -> f64 {
    let physical_radius_display = physical_radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT
        * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER;
    f64::from(display_radius) / physical_radius_display
}

#[cfg(test)]
mod tests {
    use super::{physical_scale_wake_weight, ring_plane_distance_weight};

    #[test]
    fn physical_scale_weight_fades_smoothly_to_zero() {
        assert_eq!(physical_scale_wake_weight(0.0), 1.0);
        let quarter = physical_scale_wake_weight(0.0625);
        let half = physical_scale_wake_weight(0.125);
        assert!(quarter < 1.0 && quarter > half);
        assert!(half > 0.0);
        assert_eq!(physical_scale_wake_weight(0.25), 0.0);
        assert_eq!(physical_scale_wake_weight(0.3), 0.0);
    }

    #[test]
    fn physical_scale_weight_rejects_invalid_deviation() {
        assert_eq!(physical_scale_wake_weight(f64::NAN), 0.0);
        assert_eq!(physical_scale_wake_weight(f64::INFINITY), 0.0);
        assert_eq!(physical_scale_wake_weight(-0.1), 0.0);
    }

    #[test]
    fn ring_plane_weight_is_full_through_contact_and_smoothly_fades_to_support() {
        assert_eq!(ring_plane_distance_weight(0.0, 10.0, 100.0), 1.0);
        assert_eq!(ring_plane_distance_weight(10.0, 10.0, 100.0), 1.0);
        assert!(ring_plane_distance_weight(25.0, 10.0, 100.0) < 1.0);
        assert!(ring_plane_distance_weight(25.0, 10.0, 100.0) > 0.0);
        assert!(
            ring_plane_distance_weight(70.0, 10.0, 100.0)
                < ring_plane_distance_weight(25.0, 10.0, 100.0)
        );
        assert_eq!(ring_plane_distance_weight(100.0, 10.0, 100.0), 0.0);
        assert_eq!(ring_plane_distance_weight(110.0, 10.0, 100.0), 0.0);
    }

    #[test]
    fn ring_plane_weight_rejects_non_finite_or_negative_geometry() {
        assert_eq!(ring_plane_distance_weight(f64::NAN, 1.0, 2.0), 0.0);
        assert_eq!(ring_plane_distance_weight(1.0, f64::INFINITY, 2.0), 0.0);
        assert_eq!(ring_plane_distance_weight(-1.0, 1.0, 2.0), 0.0);
        assert_eq!(ring_plane_distance_weight(1.0, 2.0, 1.0), 1.0);
    }
}
