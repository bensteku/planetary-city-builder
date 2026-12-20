use super::{RingPlaneContactSection, evaluate_ring_plane_contact_section};
use bevy::math::{DVec2, DVec3};

fn section(
    center: DVec3,
    equatorial: f64,
    polar: f64,
    spin_axis: DVec3,
) -> RingPlaneContactSection {
    evaluate_ring_plane_contact_section(center, equatorial, polar, spin_axis).unwrap()
}

fn assert_surface_samples(
    section: RingPlaneContactSection,
    center: DVec3,
    equatorial: f64,
    polar: f64,
    spin_axis: DVec3,
) {
    let spin_axis = spin_axis.normalize();
    let perpendicular = DVec2::new(
        -section.parallel_axis_ring_local.y,
        section.parallel_axis_ring_local.x,
    );
    for sample_index in 0..64 {
        let angle = std::f64::consts::TAU * f64::from(sample_index) / 64.0;
        let (sin_angle, cos_angle) = angle.sin_cos();
        let point_xy = center.truncate()
            + section.center_offset_ring_local_m
            + section.parallel_axis_ring_local * (section.parallel_semiaxis_m * cos_angle)
            + perpendicular * (section.perpendicular_semiaxis_m * sin_angle);
        let relative = DVec3::new(point_xy.x - center.x, point_xy.y - center.y, -center.z);
        let axial = relative.dot(spin_axis);
        let normalized_surface_distance = (relative.length_squared() - axial * axial)
            / equatorial.powi(2)
            + axial.powi(2) / polar.powi(2);

        assert!(point_xy.is_finite());
        assert!(normalized_surface_distance.is_finite());
        assert!((normalized_surface_distance - 1.0).abs() < 1.0e-10);
    }
}

#[test]
fn coplanar_sections_match_the_full_fitted_ellipsoid_footprint() {
    let center = DVec3::new(120.0, -30.0, 0.0);
    let spin_axis = DVec3::new(0.4, -0.7, 0.59).normalize();
    let contact = section(center, 20.0, 8.0, spin_axis);

    assert!(contact.intersects_ring_plane);
    assert_eq!(contact.center_offset_ring_local_m, DVec2::ZERO);
    let spin_projection_squared = spin_axis.truncate().length_squared();
    let expected_parallel_semiaxis = 1.0
        / (spin_projection_squared / 8.0_f64.powi(2) + spin_axis.z.powi(2) / 20.0_f64.powi(2))
            .sqrt();
    assert!((contact.parallel_semiaxis_m - expected_parallel_semiaxis).abs() < 1.0e-10);
    assert_surface_samples(contact, center, 20.0, 8.0, spin_axis);

    let projected_spin = spin_axis.truncate().normalize();
    for sample_index in 0..32 {
        let angle = std::f64::consts::TAU * f64::from(sample_index) / 32.0;
        let direction = DVec2::new(angle.cos(), angle.sin());
        let parallel = direction.dot(projected_spin);
        let current_shader_radius = 1.0
            / (parallel.powi(2) / contact.parallel_semiaxis_m.powi(2)
                + (1.0 - parallel.powi(2)) / contact.perpendicular_semiaxis_m.powi(2))
            .sqrt();
        let previous_shader_radius = 1.0
            / (1.0 / 20.0_f64.powi(2)
                + (1.0 / 8.0_f64.powi(2) - 1.0 / 20.0_f64.powi(2))
                    * direction.dot(spin_axis.truncate()).powi(2))
            .sqrt();

        assert!((current_shader_radius - previous_shader_radius).abs() < 1.0e-10);
    }
}

#[test]
fn offset_sections_shrink_and_shift_according_to_the_tilted_ellipsoid() {
    let center = DVec3::new(40.0, -5.0, 0.4);
    let spin_axis = DVec3::new(0.6, 0.2, 0.77).normalize();
    let positive = section(center, 2.0, 1.0, spin_axis);
    let negative = section(center * DVec3::new(1.0, 1.0, -1.0), 2.0, 1.0, spin_axis);

    assert!(positive.intersects_ring_plane);
    assert!(positive.center_offset_ring_local_m.length() > 0.0);
    assert!(
        positive.parallel_semiaxis_m
            < 1.0
                / (1.0 / 2.0_f64.powi(2)
                    + (1.0 / 1.0_f64.powi(2) - 1.0 / 2.0_f64.powi(2))
                        * spin_axis.truncate().length_squared())
                .sqrt()
    );
    assert!(
        (positive.center_offset_ring_local_m + negative.center_offset_ring_local_m).length()
            < 1.0e-12
    );
    assert_surface_samples(positive, center, 2.0, 1.0, spin_axis);
    assert_surface_samples(
        negative,
        center * DVec3::new(1.0, 1.0, -1.0),
        2.0,
        1.0,
        spin_axis,
    );
}

#[test]
fn shallow_and_steep_spin_axes_give_their_expected_contact_sections() {
    let shallow = section(DVec3::new(0.0, 0.0, 0.5), 2.0, 1.0, DVec3::X);
    let steep = section(DVec3::new(0.0, 0.0, 0.5), 2.0, 1.0, DVec3::Z);

    assert!(shallow.intersects_ring_plane);
    assert!(steep.intersects_ring_plane);
    assert!(shallow.parallel_semiaxis_m < steep.parallel_semiaxis_m);
    assert!((steep.parallel_semiaxis_m - 3.0_f64.sqrt()).abs() < 1.0e-12);
    assert!((steep.perpendicular_semiaxis_m - 3.0_f64.sqrt()).abs() < 1.0e-12);
    assert_surface_samples(shallow, DVec3::new(0.0, 0.0, 0.5), 2.0, 1.0, DVec3::X);
    assert_surface_samples(steep, DVec3::new(0.0, 0.0, 0.5), 2.0, 1.0, DVec3::Z);
}

#[test]
fn tangent_is_zero_area_and_distant_plane_has_no_contact() {
    let tangent = section(DVec3::new(0.0, 0.0, 1.0), 2.0, 1.0, DVec3::Z);
    let distant = section(DVec3::new(0.0, 0.0, 1.01), 2.0, 1.0, DVec3::Z);

    assert!(tangent.intersects_ring_plane);
    assert_eq!(tangent.parallel_semiaxis_m, 0.0);
    assert_eq!(tangent.perpendicular_semiaxis_m, 0.0);
    assert!(!distant.intersects_ring_plane);
    assert_eq!(distant.parallel_semiaxis_m, 0.0);
    assert_eq!(distant.perpendicular_semiaxis_m, 0.0);
}

#[test]
fn invalid_axes_and_centers_are_rejected() {
    assert!(evaluate_ring_plane_contact_section(DVec3::ZERO, 0.0, 1.0, DVec3::Z).is_none());
    assert!(evaluate_ring_plane_contact_section(DVec3::NAN, 1.0, 1.0, DVec3::Z).is_none());
    assert!(evaluate_ring_plane_contact_section(DVec3::ZERO, 1.0, 1.0, DVec3::ZERO).is_none());
}
