pub(in crate::presentation) const HILL_EXTENSION_MULTIPLIER: f64 = 2.0;
pub(in crate::presentation) const MAX_HILL_EXTENSION_RING_WIDTH_FRACTION: f64 = 0.25;
pub(in crate::presentation) const WAKE_RESPONSE_ORBITS: f64 = 0.5;
/// Approximate time for ring flow to restore the wake, in local orbital periods.
pub(in crate::presentation) const WAKE_REFILL_TIME_ORBITS: f64 = 0.5;
pub(in crate::presentation) const WAKE_MIN_SPEED_RESPONSE_FACTOR: f64 = 0.2;
pub(in crate::presentation) const MAX_WAKE_REFILL_RING_WIDTH_FRACTION: f64 = 0.25;
pub(in crate::presentation) const MAX_WAKE_REFILL_FLOW_SCALE_RADII: f64 = 10.0;
pub(in crate::presentation) const WAKE_LEADING_CLEARANCE_HILL_FRACTION: f64 = 0.35;
pub(in crate::presentation) const WAKE_TRAILING_CLEARANCE_HILL_FRACTION: f64 = 1.25;
pub(in crate::presentation) const WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION: f64 = 0.45;
pub(in crate::presentation) const WAKE_WING_HALF_WIDTH_HILL_RADII: f64 = 0.5;
pub(in crate::presentation) const WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION: f64 = 0.075;
pub(in crate::presentation) const MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION: f64 = 0.25;
pub(in crate::presentation) const WAKE_RECOVERY_START_FRACTION: f32 = 0.75;
pub(in crate::presentation) const WAKE_CROSS_TRACK_SUPPORT_WIDTHS: f32 = 3.0;
/// Bound the local statistical wake field beyond the asymmetric head.
pub(in crate::presentation) const WAKE_DENSITY_ENVELOPE_RADII: f32 = 1.75;
pub(in crate::presentation) const WAKE_TEAR_TAPER_EXPONENT: f32 = 0.65;
pub(in crate::presentation) const WAKE_TEAR_TRAILING_SHOULDER_GAIN: f32 = 0.35;
pub(in crate::presentation) const WAKE_WING_ROOT_WIDTH_FRACTION: f32 = 0.75;
pub(in crate::presentation) const WAKE_WING_WIDTH_GROWTH_END_PROGRESS: f32 = 0.35;
pub(in crate::presentation) const WAKE_HEAD_SHOULDER_DENSITY_GAIN: f32 = 0.45;
pub(in crate::presentation) const WAKE_HEAD_SHOULDER_WIDTH_RADII: f32 = 0.35;
pub(in crate::presentation) const WAKE_WING_SITE_DENSITY_GAIN: f32 = 0.15;
/// Maximum expected seeded-site count relative to the ordinary field (1.0 = unchanged).
pub(in crate::presentation) const WAKE_MAX_SITE_DENSITY: f32 = 1.5;
/// Strength of the stateless forward site-flow map around the moon.
pub(in crate::presentation) const WAKE_FLOW_MAP_STRENGTH: f32 = 0.45;
/// Radial expansion that scatters grains away from the head and compresses its shoulder.
pub(in crate::presentation) const WAKE_FLOW_RADIAL_PUSH_GAIN: f32 = 4.0;
/// Adds longitudinal expansion so sites on the moon's track also move continuously.
pub(in crate::presentation) const WAKE_FLOW_LONGITUDINAL_PUSH_GAIN: f32 = 2.5;
/// Initial response scale for the analytic radial expansion and Kepler shear map.
pub(in crate::presentation) const WAKE_FLOW_RESPONSE_FRACTION: f32 = 0.15;
/// Conservative inflation of the fitted moon envelope for continuous contact diversion.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_MOON_CONTACT_CLEARANCE_FACTOR: f32 = 1.15;
/// Cross-track recovery radius of the bounded contact-diversion flow.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII: f32 = 4.0;
/// Leading contact-diversion recovery radius along the signed wake-motion axis.
pub(in crate::presentation) const WAKE_MOON_CONTACT_LEADING_RECOVERY_RADII: f32 = 6.0;
/// Trailing contact-diversion recovery radius along the signed wake-motion axis.
pub(in crate::presentation) const WAKE_MOON_CONTACT_TRAILING_RECOVERY_RADII: f32 = 12.0;
/// Bound the shear derivative so its along-track map remains strictly increasing.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_MAX_FLOW_SHEAR_STRENGTH: f32 = 0.8;
/// Bound the radial-map derivative away from zero throughout its recovery envelope.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_MAX_FLOW_EXPANSION_STRENGTH: f32 = 3.0;
/// Strengthen radial site spreading independently of the along-track wave response.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER: f32 = 4.0;
/// Gaussian along-track width as a fraction of the shear-recovery radius.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_SHEAR_SIGMA_RECOVERY_FRACTION: f32 = 0.45;
/// Iterations for each scalar inverse in the analytic site map.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_MAP_INVERSE_ITERATIONS: i32 = 4;
/// Conservative support margin for the bounded analytic site map.
pub(in crate::presentation) const WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION: f32 = 1.5;
/// Spread core expansion over the moon-visible shoulder before returning to identity.
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_EXPANSION_RECOVERY_RADII: f32 = 3.0;
/// Smoothly restore optional site additions outside the sparse wake interior.
pub(in crate::presentation) const WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII: f32 = 0.70;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII: f32 = 1.05;
/// The Gaussian shear is near baseline by this head-radius scale.
pub(in crate::presentation) const WAKE_FLOW_RECOVERY_RADII: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RingWakeFieldParameters {
    /// Current ring-plane radius, rather than the orbit's semimajor axis.
    pub(super) orbital_radius_m: f64,
    pub(super) hill_radius_m: f64,
    pub(super) hill_extension_m: f64,
    pub(super) relative_speed_reference_m_s: f64,
    pub(super) speed_response_factor: f64,
    pub(super) refill_time_orbits: f64,
    pub(super) refill_length_m: f64,
    pub(super) leading_clearance_m: f64,
    pub(super) trailing_clearance_m: f64,
    pub(super) cross_track_clearance_m: f64,
    pub(super) wing_radial_start_m: f64,
    pub(super) wing_radial_end_m: f64,
    pub(super) wing_half_width_m: f64,
    pub(super) wing_length_m: f64,
    pub(super) support_radius_m: f64,
    pub(super) response_orbits: f64,
}

pub(super) fn derive_ring_wake_field(
    proxy_radius_m: f64,
    orbital_radius_m: f64,
    relative_speed_m_s: f64,
    local_circular_speed_m_s: f64,
    moon_mass_kg: f64,
    host_mass_kg: f64,
    ring_width_m: f64,
) -> Option<RingWakeFieldParameters> {
    if !proxy_radius_m.is_finite()
        || proxy_radius_m <= 0.0
        || !orbital_radius_m.is_finite()
        || orbital_radius_m <= 0.0
        || !relative_speed_m_s.is_finite()
        || relative_speed_m_s < 0.0
        || !local_circular_speed_m_s.is_finite()
        || local_circular_speed_m_s <= 0.0
        || !moon_mass_kg.is_finite()
        || moon_mass_kg <= 0.0
        || !host_mass_kg.is_finite()
        || host_mass_kg <= 0.0
        || !ring_width_m.is_finite()
        || ring_width_m <= 0.0
    {
        return None;
    }

    let hill_radius_m = orbital_radius_m * (moon_mass_kg / (3.0 * host_mass_kg)).cbrt();
    let relative_speed_reference_m_s = local_circular_speed_m_s;
    let speed_ratio = relative_speed_m_s / relative_speed_reference_m_s;
    let speed_response_factor = WAKE_MIN_SPEED_RESPONSE_FACTOR
        + (1.0 - WAKE_MIN_SPEED_RESPONSE_FACTOR) / (1.0 + speed_ratio * speed_ratio);
    let ring_width_cap_m = MAX_HILL_EXTENSION_RING_WIDTH_FRACTION * ring_width_m;
    let hill_extension_m = (HILL_EXTENSION_MULTIPLIER * hill_radius_m).min(ring_width_cap_m);
    let leading_clearance_m =
        proxy_radius_m + WAKE_LEADING_CLEARANCE_HILL_FRACTION * hill_extension_m;
    let trailing_clearance_m =
        proxy_radius_m + WAKE_TRAILING_CLEARANCE_HILL_FRACTION * hill_extension_m;
    let cross_track_clearance_m =
        proxy_radius_m + WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION * hill_extension_m;

    // Let the shear wings emerge from the asymmetric head's radial shoulder.
    let wing_radial_start_m = cross_track_clearance_m;
    let requested_wing_span_m = hill_extension_m;
    let maximum_wing_length_m = MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION * ring_width_m;
    let inner_start_ratio = 1.0 - wing_radial_start_m / orbital_radius_m;
    if inner_start_ratio <= 0.0 || WAKE_RESPONSE_ORBITS <= 0.0 {
        return None;
    }

    // The inner branch has the larger Kepler shear. Invert that exact
    // displacement to cap radial span without an iterative solve each frame.
    let response_angle = std::f64::consts::TAU * WAKE_RESPONSE_ORBITS;
    let maximum_inner_power =
        inner_start_ratio.powf(-1.5) + maximum_wing_length_m / (orbital_radius_m * response_angle);
    let maximum_inner_end_ratio = maximum_inner_power.powf(-2.0 / 3.0);
    let maximum_wing_span_m =
        (orbital_radius_m * (1.0 - maximum_inner_end_ratio) - wing_radial_start_m).max(0.0);
    let wing_span_m = requested_wing_span_m.min(maximum_wing_span_m);
    let wing_radial_end_m = wing_radial_start_m + wing_span_m;
    let wing_length_m = keplerian_shear_wing_length_m(
        wing_radial_start_m,
        wing_span_m,
        orbital_radius_m,
        WAKE_RESPONSE_ORBITS,
    );
    let wing_half_width_m = (WAKE_WING_HALF_WIDTH_HILL_RADII * hill_radius_m)
        .min(WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION * ring_width_m);
    let proxy_support_radius_m = proxy_radius_m;
    let teardrop_support_radius_m = trailing_clearance_m.hypot(cross_track_clearance_m)
        * f64::from(WAKE_DENSITY_ENVELOPE_RADII);
    let flow_scale_m = leading_clearance_m
        .max(trailing_clearance_m)
        .max(cross_track_clearance_m)
        .max(proxy_radius_m);
    let mean_motion_rad_s = local_circular_speed_m_s / orbital_radius_m;
    let hill_shear_speed_m_s = 1.5 * mean_motion_rad_s * hill_radius_m;
    let refill_time_s = std::f64::consts::TAU * WAKE_REFILL_TIME_ORBITS / mean_motion_rad_s;
    let minimum_refill_length_m = f64::from(WAKE_FLOW_RECOVERY_RADII) * flow_scale_m;
    let refill_length_cap_m = (MAX_WAKE_REFILL_RING_WIDTH_FRACTION * ring_width_m)
        .min(MAX_WAKE_REFILL_FLOW_SCALE_RADII * flow_scale_m)
        .max(minimum_refill_length_m);
    let requested_refill_length_m = relative_speed_m_s.max(hill_shear_speed_m_s) * refill_time_s;
    let refill_length_m = requested_refill_length_m
        .max(minimum_refill_length_m)
        .min(refill_length_cap_m);
    let flow_support_radius_m = flow_scale_m
        * (f64::from(WAKE_FLOW_RECOVERY_RADII)
            + f64::from(WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION));
    let contact_flow_support_radius_m = flow_scale_m
        * (f64::from(
            WAKE_MOON_CONTACT_LEADING_RECOVERY_RADII.max(WAKE_MOON_CONTACT_TRAILING_RECOVERY_RADII),
        ) + f64::from(WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION));
    let wing_support_radius_m = wing_radial_end_m
        .hypot(wing_length_m + f64::from(WAKE_CROSS_TRACK_SUPPORT_WIDTHS) * wing_half_width_m);
    let refill_support_radius_m = refill_length_m
        .hypot(f64::from(WAKE_CROSS_TRACK_SUPPORT_WIDTHS) * cross_track_clearance_m)
        + f64::from(WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION) * flow_scale_m;
    let support_radius_m = proxy_support_radius_m
        .max(teardrop_support_radius_m)
        .max(flow_support_radius_m)
        .max(contact_flow_support_radius_m)
        .max(wing_support_radius_m)
        .max(refill_support_radius_m);

    let values = [
        hill_radius_m,
        hill_extension_m,
        leading_clearance_m,
        trailing_clearance_m,
        cross_track_clearance_m,
        wing_radial_start_m,
        wing_radial_end_m,
        wing_half_width_m,
        wing_length_m,
        relative_speed_reference_m_s,
        speed_response_factor,
        refill_length_m,
        support_radius_m,
        flow_support_radius_m,
        contact_flow_support_radius_m,
    ];
    if values.iter().any(|value| !value.is_finite()) {
        return None;
    }

    Some(RingWakeFieldParameters {
        orbital_radius_m,
        hill_radius_m,
        hill_extension_m,
        relative_speed_reference_m_s,
        speed_response_factor,
        refill_time_orbits: WAKE_REFILL_TIME_ORBITS,
        refill_length_m,
        leading_clearance_m,
        trailing_clearance_m,
        cross_track_clearance_m,
        wing_radial_start_m,
        wing_radial_end_m,
        wing_half_width_m,
        wing_length_m,
        support_radius_m,
        response_orbits: WAKE_RESPONSE_ORBITS,
    })
}

fn keplerian_shear_displacement_m(radial_offset_m: f64, orbital_radius_m: f64, orbits: f64) -> f64 {
    let local_orbit_ratio = (1.0 + radial_offset_m / orbital_radius_m).max(0.001);
    orbital_radius_m * std::f64::consts::TAU * orbits * (local_orbit_ratio.powf(-1.5) - 1.0)
}

fn keplerian_shear_wing_length_m(
    radial_start_m: f64,
    radial_span_m: f64,
    orbital_radius_m: f64,
    orbits: f64,
) -> f64 {
    [-1.0_f64, 1.0]
        .into_iter()
        .map(|side| {
            let start = side * radial_start_m;
            let end = side * (radial_start_m + radial_span_m);
            (keplerian_shear_displacement_m(end, orbital_radius_m, orbits)
                - keplerian_shear_displacement_m(start, orbital_radius_m, orbits))
            .abs()
        })
        .fold(0.0, f64::max)
}

#[cfg(test)]
fn propeller_centerline_y(radial_offset_m: f64, field: RingWakeFieldParameters) -> f64 {
    let radial_distance_m = radial_offset_m.abs();
    if radial_distance_m < field.wing_radial_start_m || radial_distance_m > field.wing_radial_end_m
    {
        return 0.0;
    }

    let side = radial_offset_m.signum();
    let launch_offset = side * field.wing_radial_start_m;
    keplerian_shear_displacement_m(
        radial_offset_m,
        field.orbital_radius_m,
        field.response_orbits,
    ) - keplerian_shear_displacement_m(launch_offset, field.orbital_radius_m, field.response_orbits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_field() -> RingWakeFieldParameters {
        derive_ring_wake_field(1_000.0, 100_000.0, 0.0, 1.0, 1.0e18, 1.0e26, 40_000.0).unwrap()
    }

    #[test]
    fn hill_extension_and_wing_dimensions_obey_ring_width_caps() {
        let field = derive_ring_wake_field(1.0, 100.0, 0.0, 1.0, 0.3, 1.0, 20.0).unwrap();

        assert_eq!(field.hill_extension_m, 0.25 * 20.0);
        assert!(field.wing_length_m <= MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION * 20.0);
        assert_eq!(
            field.wing_half_width_m,
            WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION * 20.0
        );
        assert_eq!(field.wing_radial_start_m, field.cross_track_clearance_m);
    }

    #[test]
    fn keplerian_shear_carries_inner_and_outer_wings_in_opposite_directions() {
        let field = sample_field();
        let radial_offset =
            field.wing_radial_start_m + (field.wing_radial_end_m - field.wing_radial_start_m) * 0.5;

        assert!(propeller_centerline_y(radial_offset, field) < 0.0);
        assert!(propeller_centerline_y(-radial_offset, field) > 0.0);
        assert_eq!(
            propeller_centerline_y(field.wing_radial_start_m, field),
            0.0
        );
    }

    #[test]
    fn momentum_clearance_is_shorter_ahead_than_behind() {
        let field = sample_field();

        assert!(field.leading_clearance_m < field.trailing_clearance_m);
        assert!(field.leading_clearance_m < field.cross_track_clearance_m);
        assert!(field.cross_track_clearance_m < field.trailing_clearance_m);
    }

    #[test]
    fn support_radius_contains_proxy_teardrop_and_shear_wings() {
        let field = sample_field();
        let proxy_support = 1_000.0;
        let teardrop_support = field
            .trailing_clearance_m
            .hypot(field.cross_track_clearance_m)
            * f64::from(WAKE_DENSITY_ENVELOPE_RADII);
        let wing_support = field.wing_radial_end_m.hypot(
            field.wing_length_m
                + f64::from(WAKE_CROSS_TRACK_SUPPORT_WIDTHS) * field.wing_half_width_m,
        );

        assert!(field.support_radius_m >= proxy_support);
        assert!(field.support_radius_m >= teardrop_support);
        assert!(field.support_radius_m >= wing_support);
    }

    #[test]
    fn invalid_physical_inputs_do_not_create_a_wake_field() {
        assert!(derive_ring_wake_field(0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0).is_none());
        assert!(derive_ring_wake_field(1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0).is_none());
        assert!(derive_ring_wake_field(1.0, 1.0, 0.0, 1.0, 1.0, 1.0, f64::NAN).is_none());
    }
}
