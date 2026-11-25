use bevy::prelude::{Resource, Vec3};

use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, EARTH_RADIUS_M, OrbitalPosition, SOLAR_RADIUS_M,
};

const PLANET_ORBIT_REFERENCE_DISTANCE_M: f64 = 0.3 * ASTRONOMICAL_UNIT_M;
const PLANET_ORBIT_LOG_SCALE: f64 = 14.0;
const MOON_ORBIT_REFERENCE_DISTANCE_M: f64 = 100_000_000.0;
const MOON_ORBIT_LOG_SCALE: f64 = 0.35;
const MOON_ORBIT_CLEARANCE: f64 = 0.2;

/// Maps physical records to a deliberately exaggerated strategic system view.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct DisplayScale;

impl Default for DisplayScale {
    fn default() -> Self {
        Self
    }
}

impl DisplayScale {
    /// Maps a parent-relative offset to display space while preserving its direction.
    ///
    /// Planet lanes use `14 × ln(1 + r / 0.3 AU)`. Moon lanes are parent-relative and
    /// start beyond the displayed parent and moon radii, with a small clearance. The same
    /// mapping is used for orbit paths and animated body positions.
    pub fn map_orbital_offset(
        self,
        physical_offset_m: OrbitalPosition,
        body_kind: BodyKind,
        parent_display_radius: f32,
        body_display_radius: f32,
    ) -> Vec3 {
        let distance_m = physical_offset_m
            .x_m
            .hypot(physical_offset_m.y_m)
            .hypot(physical_offset_m.z_m);
        if distance_m == 0.0 {
            return Vec3::ZERO;
        }
        if !distance_m.is_finite() {
            return Vec3::splat(f32::NAN);
        }

        let display_distance = match body_kind {
            BodyKind::Star => 0.0,
            BodyKind::RockyPlanet | BodyKind::GasGiant => {
                PLANET_ORBIT_LOG_SCALE * (distance_m / PLANET_ORBIT_REFERENCE_DISTANCE_M).ln_1p()
            }
            BodyKind::RockyMoon | BodyKind::IcyMoon => {
                f64::from(parent_display_radius)
                    + f64::from(body_display_radius)
                    + MOON_ORBIT_CLEARANCE
                    + MOON_ORBIT_LOG_SCALE * (distance_m / MOON_ORBIT_REFERENCE_DISTANCE_M).ln_1p()
            }
        };
        let factor = display_distance / distance_m;
        Vec3::new(
            (physical_offset_m.x_m * factor) as f32,
            (physical_offset_m.y_m * factor) as f32,
            (physical_offset_m.z_m * factor) as f32,
        )
    }

    /// Exaggerates body size by class, keeping moons visually distinct from planets.
    pub fn map_body_radius(self, physical_radius_m: f64, kind: BodyKind) -> f32 {
        if !physical_radius_m.is_finite() || physical_radius_m < 0.0 {
            return f32::NAN;
        }

        let scaled_radius = match kind {
            BodyKind::Star => 0.95 + 0.08 * (physical_radius_m / SOLAR_RADIUS_M).ln_1p(),
            BodyKind::RockyPlanet => 0.36 + 0.14 * (physical_radius_m / EARTH_RADIUS_M).ln_1p(),
            BodyKind::GasGiant => 0.55 + 0.15 * (physical_radius_m / EARTH_RADIUS_M).ln_1p(),
            BodyKind::RockyMoon | BodyKind::IcyMoon => {
                0.12 + 0.03 * (physical_radius_m / EARTH_RADIUS_M).ln_1p()
            }
        };
        scaled_radius as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::OrbitElements;

    #[test]
    fn planetary_distance_mapping_is_monotonic_and_preserves_direction() {
        let scale = DisplayScale;
        let near = scale.map_orbital_offset(
            OrbitalPosition {
                x_m: ASTRONOMICAL_UNIT_M,
                y_m: 0.0,
                z_m: 0.0,
            },
            BodyKind::RockyPlanet,
            0.0,
            0.4,
        );
        let far = scale.map_orbital_offset(
            OrbitalPosition {
                x_m: 10.0 * ASTRONOMICAL_UNIT_M,
                y_m: 0.0,
                z_m: 0.0,
            },
            BodyKind::GasGiant,
            0.0,
            0.8,
        );
        let diagonal = scale.map_orbital_offset(
            OrbitalPosition {
                x_m: 3.0e8,
                y_m: 4.0e8,
                z_m: 0.0,
            },
            BodyKind::RockyPlanet,
            0.0,
            0.4,
        );

        assert!(near.x < far.x);
        assert!(diagonal.x > 0.0 && diagonal.y > 0.0);
        assert!((diagonal.y / diagonal.x - 4.0 / 3.0).abs() < 1.0e-6);
    }

    #[test]
    fn moon_mapping_clears_parent_and_remains_parent_relative() {
        let scale = DisplayScale;
        let parent_radius = 0.5;
        let moon_radius = 0.12;
        let mapped = scale.map_orbital_offset(
            OrbitalPosition {
                x_m: 200_000_000.0,
                y_m: 0.0,
                z_m: 0.0,
            },
            BodyKind::RockyMoon,
            parent_radius,
            moon_radius,
        );

        assert!(mapped.x > parent_radius + moon_radius + MOON_ORBIT_CLEARANCE as f32);
        assert!(mapped.x < 2.0);
    }

    #[test]
    fn body_sizes_are_class_appropriate_and_do_not_mutate_physical_values() {
        let scale = DisplayScale;
        let earth_radius_m = EARTH_RADIUS_M;
        let rocky = scale.map_body_radius(earth_radius_m, BodyKind::RockyPlanet);
        let gas = scale.map_body_radius(8.0 * earth_radius_m, BodyKind::GasGiant);
        let moon = scale.map_body_radius(0.3 * earth_radius_m, BodyKind::IcyMoon);
        let star = scale.map_body_radius(SOLAR_RADIUS_M, BodyKind::Star);

        assert!(gas > rocky && rocky > moon);
        assert!(star > gas);
        assert_eq!(earth_radius_m, EARTH_RADIUS_M);
    }

    #[test]
    fn path_and_animated_position_share_the_same_display_mapping() {
        let orbit = OrbitElements {
            semi_major_axis_m: ASTRONOMICAL_UNIT_M,
            eccentricity: 0.05,
            inclination_rad: 0.0,
            longitude_ascending_node_rad: 0.0,
            argument_of_periapsis_rad: 0.4,
            mean_anomaly_at_epoch_rad: 0.0,
        };
        let period_s = orbit.period_s(1.0e20, 1.0e15);
        let animated = orbit
            .position_at_seconds(1.0e20, 1.0e15, period_s * 0.25)
            .unwrap();
        let path = orbit
            .position_at_mean_anomaly(std::f64::consts::FRAC_PI_2)
            .unwrap();
        let scale = DisplayScale;
        let animated_display = scale.map_orbital_offset(animated, BodyKind::RockyPlanet, 0.0, 0.4);
        let path_display = scale.map_orbital_offset(path, BodyKind::RockyPlanet, 0.0, 0.4);

        assert!((animated_display - path_display).length() < 1.0e-5);
    }
}
