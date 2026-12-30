use super::*;

fn profile() -> AccretionDiskVisualProfile {
    AccretionDiskVisualProfile {
        seed: 1,
        relative_extent: 0.2,
        inner_radius_fraction: 0.2,
        thickness_fraction: 0.05,
        turbulence_strength: 0.6,
        rotation_period_simulation_s: 100.0,
        phase_at_epoch_rad: 0.0,
        emission_gain: 0.8,
        outer_color_srgb: [0.8, 0.1, 0.05],
        inner_color_srgb: [1.0, 0.8, 0.5],
        eddington_fraction: 1.0e-3,
        lensing_strength: 0.0,
        shadow_radius_fraction: 0.0,
        lensing_proxy_half_height_fraction: 0.05,
    }
}

#[test]
fn physical_scale_maps_disk_outer_radius_from_meters() {
    let mut display_scale = DisplayScale::default();
    display_scale.set_mode(ScaleMode::Physical);
    display_scale.advance(10.0, 0.0, false);

    let radius = rendered_outer_radius_display_units(
        profile(),
        2.0e9,
        &display_scale,
        10_000.0,
        10.0,
        Some(100.0),
    );

    assert!((radius - 0.2).abs() < 1.0e-6);
}

#[test]
fn adaptive_and_presentation_modes_cap_disk_inside_planet_surface_clearance() {
    for mode in [ScaleMode::Adaptive, ScaleMode::Presentation] {
        let mut display_scale = DisplayScale::default();
        display_scale.set_mode(mode);
        display_scale.advance(10.0, 0.0, false);

        let radius = rendered_outer_radius_display_units(
            profile(),
            2.0e9,
            &display_scale,
            1_000.0,
            1.0,
            Some(9.0),
        );
        let physical_radius = display_scale
            .map_orbital_offset_blended(
                OrbitalPosition {
                    x_m: 2.0e9,
                    y_m: 0.0,
                    z_m: 0.0,
                },
                BodyKind::RockyPlanet,
                0.0,
                1.0,
                display_scale.blend(),
            )
            .length();

        assert!(radius <= 9.0 * PLANET_SURFACE_CLEARANCE_FRACTION + 1.0e-5);
        assert!(radius > physical_radius);
    }
}

#[test]
fn presentation_scale_keeps_the_styled_extent_when_no_planet_orbit_exists() {
    let display_scale = DisplayScale::default();
    let radius =
        rendered_outer_radius_display_units(profile(), 2.0e9, &display_scale, 100.0, 1.0, None);

    assert_eq!(radius, 64.0);
}
