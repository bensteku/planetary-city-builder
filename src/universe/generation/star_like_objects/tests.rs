use super::*;

#[test]
fn disk_pole_prior_is_deterministic_with_a_narrow_component_and_isotropic_tail() {
    let settings = AccretionDiskGenerationSettings::default();
    let first = sample_accretion_disk_pole(71, settings);
    let repeated = sample_accretion_disk_pole(71, settings);
    assert_eq!(first, repeated);

    let max_tilt_cosine = settings.system_plane_alignment_max_tilt_rad.cos();
    let mut near_plane_count = 0;
    let mut high_tilt_count = 0;
    for seed in 0..1024 {
        let pole = sample_accretion_disk_pole(seed, settings);
        let length = pole
            .iter()
            .map(|component| component * component)
            .sum::<f64>();
        assert!((length - 1.0).abs() < 1.0e-12);
        if pole[2].abs() >= max_tilt_cosine {
            near_plane_count += 1;
        }
        if pole[2].abs() < 0.5 {
            high_tilt_count += 1;
        }
    }

    assert!((700..=850).contains(&near_plane_count));
    assert!(high_tilt_count > 80);
}

#[test]
fn accreting_neutron_star_disk_orientation_is_independent_of_spin_orientation() {
    let body = generate_fixture_body(
        2026,
        SystemId(1),
        StarLikeObjectFixture::AccretingNeutronStar,
    )
    .expect("neutron-star fixture generates");
    let disk = body.accretion_disk.expect("fixture has a disk");

    assert_ne!(disk.pole_system, body.spin.pole_system);
    assert!(disk.is_valid());
}
