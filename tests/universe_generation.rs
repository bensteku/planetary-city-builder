use bevy::prelude::World;
use planetary_city_builder::universe::{
    BodyId, BodyKind, BodyPath, BodyRecord, CountRange, EARTH_RADIUS_M,
    GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION, GeneratedSystemMetadata, GeneratedSystemSnapshot,
    GeneratedSystemSnapshotError, GenerationConfig, GenerationConfigError, GenerationOverrides,
    HABITABILITY_SCREEN_ALGORITHM_VERSION, HabitabilityScreenRuntime, InstallError,
    MAX_MINOR_MOONS_PER_PLANET, MAX_MOONS_PER_PLANET, MAX_MOONS_PER_SYSTEM, MAX_PLANETS,
    MIN_PLANET_SPACING_RATIO, MOON_SPACING_RATIO, MajorMoonGenerationSettings,
    MinorMoonGenerationSettings, OrbitalFamilyId, SystemId, ValueRange, format_system_summary,
    generate_system, install_generated_system,
};

fn generated(seed: u64) -> planetary_city_builder::universe::GeneratedSystem {
    generate_system(SystemId(1), seed, &GenerationConfig::default()).expect("default config")
}

fn with_overrides(overrides: GenerationOverrides) -> GenerationConfig {
    GenerationConfig {
        overrides,
        ..GenerationConfig::default()
    }
}

fn assert_f64_round_trip(expected: f64, restored: f64) {
    let tolerance = 1.0e-14 * expected.abs().max(1.0);
    assert!((expected - restored).abs() <= tolerance);
}

fn assert_habitability_screen_round_trip(
    expected: &planetary_city_builder::universe::HabitabilityScreen,
    restored: &planetary_city_builder::universe::HabitabilityScreen,
) {
    assert_eq!(restored.algorithm_version, expected.algorithm_version);
    assert_eq!(restored.settings, expected.settings);
    assert_eq!(restored.planet_assessments, expected.planet_assessments);
    assert_eq!(restored.families.len(), expected.families.len());
    for (expected_family, restored_family) in expected.families.iter().zip(&restored.families) {
        assert_eq!(restored_family.id, expected_family.id);
        match (
            expected_family.plane_reference,
            restored_family.plane_reference,
        ) {
            (Some(expected_orbit), Some(restored_orbit)) => {
                assert_f64_round_trip(
                    expected_orbit.semi_major_axis_m,
                    restored_orbit.semi_major_axis_m,
                );
                assert_f64_round_trip(expected_orbit.eccentricity, restored_orbit.eccentricity);
                assert_f64_round_trip(
                    expected_orbit.inclination_rad,
                    restored_orbit.inclination_rad,
                );
                assert_f64_round_trip(
                    expected_orbit.longitude_ascending_node_rad,
                    restored_orbit.longitude_ascending_node_rad,
                );
                assert_f64_round_trip(
                    expected_orbit.argument_of_periapsis_rad,
                    restored_orbit.argument_of_periapsis_rad,
                );
                assert_f64_round_trip(
                    expected_orbit.mean_anomaly_at_epoch_rad,
                    restored_orbit.mean_anomaly_at_epoch_rad,
                );
            }
            (None, None) => {}
            _ => panic!("snapshot changed whether a family had a reference plane"),
        }
        assert_f64_round_trip(
            expected_family.stable_semi_major_axis_range_m.min,
            restored_family.stable_semi_major_axis_range_m.min,
        );
        assert_f64_round_trip(
            expected_family.stable_semi_major_axis_range_m.max,
            restored_family.stable_semi_major_axis_range_m.max,
        );
        assert_f64_round_trip(
            expected_family.grid_half_extent_m,
            restored_family.grid_half_extent_m,
        );
        assert_eq!(restored_family.cells.len(), expected_family.cells.len());
        for (expected_cell, restored_cell) in
            expected_family.cells.iter().zip(&restored_family.cells)
        {
            assert_eq!(
                restored_cell.stable_circular_reference_radius,
                expected_cell.stable_circular_reference_radius
            );
            assert_eq!(
                restored_cell.within_flux_range,
                expected_cell.within_flux_range
            );
            match (expected_cell.mean_flux_earth, restored_cell.mean_flux_earth) {
                (Some(expected_flux), Some(restored_flux)) => {
                    assert_f64_round_trip(expected_flux, restored_flux);
                }
                (None, None) => {}
                _ => panic!("snapshot changed whether a cell had a valid flux sample"),
            }
        }
    }
}

#[path = "universe_generation/generated_records.rs"]
mod generated_records;
#[path = "universe_generation/generation_validation.rs"]
mod generation_validation;
#[path = "universe_generation/habitability_generation.rs"]
mod habitability_generation;
#[path = "universe_generation/planet_population.rs"]
mod planet_population;
#[path = "universe_generation/system_runtime.rs"]
mod system_runtime;

fn orbital_plane_normal(orbit: planetary_city_builder::universe::OrbitElements) -> [f64; 3] {
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    [
        sin_inclination * sin_node,
        -sin_inclination * cos_node,
        cos_inclination,
    ]
}
