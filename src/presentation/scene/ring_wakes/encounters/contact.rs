use bevy::math::{DVec2, DVec3};

const MIN_PROJECTED_SPIN_LENGTH: f64 = 1.0e-12;

/// Exact plane section of the spin-invariant fitted ellipsoid.
/// Axes are ordered parallel and perpendicular to the spin-axis projection into the ring plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::presentation) struct RingPlaneContactSection {
    pub(in crate::presentation) intersects_ring_plane: bool,
    pub(in crate::presentation) center_offset_ring_local_m: DVec2,
    pub(in crate::presentation) parallel_semiaxis_m: f64,
    pub(in crate::presentation) perpendicular_semiaxis_m: f64,
    pub(in crate::presentation) parallel_axis_ring_local: DVec2,
    pub(in crate::presentation) signed_plane_offset_m: f64,
    pub(in crate::presentation) vertical_half_extent_m: f64,
}

/// Intersect the ring plane `z = 0` with an ellipsoid centered at `center_ring_local_m`.
/// The returned section is a filled ellipse; tangency is represented by a zero-area section.
pub(in crate::presentation::scene::ring_wakes) fn evaluate_ring_plane_contact_section(
    center_ring_local_m: DVec3,
    equatorial_semiaxis_m: f64,
    polar_semiaxis_m: f64,
    spin_axis_ring_local: DVec3,
) -> Option<RingPlaneContactSection> {
    if !center_ring_local_m.is_finite()
        || !equatorial_semiaxis_m.is_finite()
        || equatorial_semiaxis_m <= 0.0
        || !polar_semiaxis_m.is_finite()
        || polar_semiaxis_m <= 0.0
        || !spin_axis_ring_local.is_finite()
    {
        return None;
    }
    let spin_axis = spin_axis_ring_local.try_normalize()?;
    let projected_spin = spin_axis.truncate();
    let projected_spin_length = projected_spin.length();
    let parallel_axis_ring_local = if projected_spin_length > MIN_PROJECTED_SPIN_LENGTH {
        projected_spin / projected_spin_length
    } else {
        DVec2::X
    };

    let equatorial_inverse_squared = 1.0 / equatorial_semiaxis_m.powi(2);
    let polar_inverse_squared = 1.0 / polar_semiaxis_m.powi(2);
    let inverse_squared_delta = polar_inverse_squared - equatorial_inverse_squared;
    let projected_spin_squared = projected_spin.length_squared();
    let parallel_quadratic =
        equatorial_inverse_squared + inverse_squared_delta * projected_spin_squared;
    let vertical_half_extent_squared = equatorial_semiaxis_m.powi(2)
        + (polar_semiaxis_m.powi(2) - equatorial_semiaxis_m.powi(2)) * spin_axis.z.powi(2);
    if !parallel_quadratic.is_finite()
        || parallel_quadratic <= 0.0
        || !vertical_half_extent_squared.is_finite()
        || vertical_half_extent_squared <= 0.0
    {
        return None;
    }
    let vertical_half_extent_m = vertical_half_extent_squared.sqrt();
    let signed_plane_offset_m = center_ring_local_m.z;
    let normalized_plane_offset_squared =
        signed_plane_offset_m.powi(2) / vertical_half_extent_squared;
    if !normalized_plane_offset_squared.is_finite() {
        return None;
    }
    let intersects_ring_plane = normalized_plane_offset_squared <= 1.0;
    if !intersects_ring_plane {
        return Some(RingPlaneContactSection {
            intersects_ring_plane,
            signed_plane_offset_m,
            vertical_half_extent_m,
            parallel_axis_ring_local,
            ..RingPlaneContactSection::default()
        });
    }

    let remaining_surface_fraction = (1.0 - normalized_plane_offset_squared).max(0.0);
    let parallel_semiaxis_m = (remaining_surface_fraction / parallel_quadratic).sqrt();
    let perpendicular_semiaxis_m = (remaining_surface_fraction / equatorial_inverse_squared).sqrt();
    let center_offset_along_spin =
        inverse_squared_delta * projected_spin_length * spin_axis.z * signed_plane_offset_m
            / parallel_quadratic;
    let center_offset_ring_local_m = parallel_axis_ring_local * center_offset_along_spin;
    let section = RingPlaneContactSection {
        intersects_ring_plane,
        center_offset_ring_local_m,
        parallel_semiaxis_m,
        perpendicular_semiaxis_m,
        parallel_axis_ring_local,
        signed_plane_offset_m,
        vertical_half_extent_m,
    };
    section_is_finite(section).then_some(section)
}

fn section_is_finite(section: RingPlaneContactSection) -> bool {
    section.center_offset_ring_local_m.is_finite()
        && section.parallel_semiaxis_m.is_finite()
        && section.perpendicular_semiaxis_m.is_finite()
        && section.parallel_axis_ring_local.is_finite()
        && section.signed_plane_offset_m.is_finite()
        && section.vertical_half_extent_m.is_finite()
}

#[cfg(test)]
#[path = "contact/tests.rs"]
mod tests;
