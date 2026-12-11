use bevy::math::Vec3;

const MAX_LOG_POLAR_TO_EQUATOR_RATIO: f64 = 4.158_883_083_359_672;
const ENCLOSURE_MARGIN: f64 = 1.025;
const FIT_ITERATIONS: usize = 64;

/// A spin-invariant ellipsoid of revolution in body radii, around local +Z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct MinorBodyInteractionEnvelope {
    pub(in crate::presentation) equatorial_semiaxis: f32,
    pub(in crate::presentation) polar_semiaxis: f32,
}

pub(super) fn fit_spin_invariant_envelope(
    points_body_local: impl IntoIterator<Item = Vec3>,
) -> Option<MinorBodyInteractionEnvelope> {
    let radial_axial_squares = points_body_local
        .into_iter()
        .map(|point| {
            if !point.is_finite() {
                return None;
            }
            Some((
                f64::from(point.x).powi(2) + f64::from(point.y).powi(2),
                f64::from(point.z).powi(2),
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    if radial_axial_squares.is_empty() {
        return None;
    }

    // For a polar/equatorial ratio t, the smallest enclosing equatorial axis
    // is max(sqrt(rho^2 + z^2/t^2)). Minimize ellipsoid volume over log(t).
    // The log-volume objective is convex for this bounded, axisymmetric fit.
    let mut lower = -MAX_LOG_POLAR_TO_EQUATOR_RATIO;
    let mut upper = MAX_LOG_POLAR_TO_EQUATOR_RATIO;
    let inverse_golden_ratio = (5.0_f64.sqrt() - 1.0) * 0.5;
    let mut left_probe = upper - inverse_golden_ratio * (upper - lower);
    let mut right_probe = lower + inverse_golden_ratio * (upper - lower);
    let mut left_value = log_enclosing_volume(left_probe, &radial_axial_squares);
    let mut right_value = log_enclosing_volume(right_probe, &radial_axial_squares);

    for _ in 0..FIT_ITERATIONS {
        if left_value <= right_value {
            upper = right_probe;
            right_probe = left_probe;
            right_value = left_value;
            left_probe = upper - inverse_golden_ratio * (upper - lower);
            left_value = log_enclosing_volume(left_probe, &radial_axial_squares);
        } else {
            lower = left_probe;
            left_probe = right_probe;
            left_value = right_value;
            right_probe = lower + inverse_golden_ratio * (upper - lower);
            right_value = log_enclosing_volume(right_probe, &radial_axial_squares);
        }
    }

    let log_polar_ratio = (lower + upper) * 0.5;
    let inverse_ratio_squared = (-2.0 * log_polar_ratio).exp();
    let equatorial_squared = radial_axial_squares
        .iter()
        .map(|(radial_squared, axial_squared)| {
            radial_squared + axial_squared * inverse_ratio_squared
        })
        .fold(0.0_f64, f64::max);
    let equatorial = equatorial_squared.sqrt() * ENCLOSURE_MARGIN;
    let polar = equatorial * log_polar_ratio.exp();
    let envelope = MinorBodyInteractionEnvelope {
        equatorial_semiaxis: equatorial as f32,
        polar_semiaxis: polar as f32,
    };
    (envelope.equatorial_semiaxis.is_finite()
        && envelope.polar_semiaxis.is_finite()
        && envelope.equatorial_semiaxis > 0.0
        && envelope.polar_semiaxis > 0.0)
        .then_some(envelope)
}

fn log_enclosing_volume(log_polar_ratio: f64, samples: &[(f64, f64)]) -> f64 {
    let inverse_ratio_squared = (-2.0 * log_polar_ratio).exp();
    let maximum_equatorial_squared = samples
        .iter()
        .map(|(radial_squared, axial_squared)| {
            radial_squared + axial_squared * inverse_ratio_squared
        })
        .fold(0.0_f64, f64::max);
    log_polar_ratio + 1.5 * maximum_equatorial_squared.ln()
}

#[cfg(test)]
pub(super) fn contains_point(
    envelope: MinorBodyInteractionEnvelope,
    point_body_local: Vec3,
) -> bool {
    let equatorial_squared = envelope.equatorial_semiaxis.powi(2);
    let polar_squared = envelope.polar_semiaxis.powi(2);
    let normalized_radius_squared = (point_body_local.x.powi(2) + point_body_local.y.powi(2))
        / equatorial_squared
        + point_body_local.z.powi(2) / polar_squared;
    normalized_radius_squared.is_finite() && normalized_radius_squared <= 1.0 + 1.0e-5
}
