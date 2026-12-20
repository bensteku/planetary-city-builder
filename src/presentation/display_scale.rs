use bevy::prelude::{Resource, Vec3};
use serde::{Deserialize, Serialize};

use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, EARTH_RADIUS_M, OrbitElements, OrbitalPosition, SOLAR_RADIUS_M,
};

const PLANET_ORBIT_REFERENCE_DISTANCE_M: f64 = 0.3 * ASTRONOMICAL_UNIT_M;
/// Presentation-mode logarithmic orbit coefficient, in system-scene display units.
const PLANET_ORBIT_LOG_SCALE: f64 = 14.0;
const ADAPTIVE_PLANET_ORBIT_REFERENCE_DISTANCE_M: f64 = ASTRONOMICAL_UNIT_M;
/// Adaptive mapped distance in system-scene display units at the reference AU.
const ADAPTIVE_PLANET_ORBIT_REFERENCE_DISPLAY_DISTANCE: f64 = 20.5;
const ADAPTIVE_PLANET_ORBIT_EXPONENT: f64 = 0.43;
const MOON_ORBIT_REFERENCE_DISTANCE_M: f64 = 100_000_000.0;
/// Moon-orbit logarithmic coefficient, in system-scene display units.
const MOON_ORBIT_LOG_SCALE: f64 = 0.35;
/// Minimum center-to-center moon-orbit clearance, in system-scene display units.
const MOON_ORBIT_CLEARANCE: f64 = 0.2;
const FULL_PHYSICAL_BLEND_DISTANCE: f32 = 1.0e-4;
const MINOR_FOCUS_FULL_ADAPTIVE_DISTANCE: f32 = 32.0;
const STANDARD_SCALE_BLEND_RATE: f32 = 8.0;
const MINOR_FOCUS_SCALE_BLEND_RATE: f32 = 32.0;

/// Chooses which display-space scale profile the system scene uses.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleMode {
    #[default]
    Adaptive,
    Presentation,
    Physical,
}

/// Maps physical records to presentation or physical display space.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct DisplayScale {
    mode: ScaleMode,
    blend: f32,
    adaptive_context_spacing_scale: f32,
}

impl Default for DisplayScale {
    fn default() -> Self {
        Self {
            mode: ScaleMode::Adaptive,
            blend: 0.0,
            adaptive_context_spacing_scale: 1.0,
        }
    }
}

impl DisplayScale {
    /// Physical meters represented by one system-scene display-space unit.
    pub const METERS_PER_DISPLAY_UNIT: f64 = 10_000_000_000.0;
    /// Dimensionless enlargement applied to physical radii when mapping meters into display units.
    pub const PHYSICAL_RADIUS_MULTIPLIER: f64 = 1.05;
    /// Matches the gas-giant close-up crop for detailed stellar surface views.
    pub const STAR_MAX_VIEW_FRACTION: f32 = 2.0;
    pub const MAJOR_PLANET_MAX_VIEW_FRACTION: f32 = 0.75;
    /// Gas-giant close views crop the opaque cloud-top sphere while keeping the camera outside it.
    pub const GAS_GIANT_MAX_VIEW_FRACTION: f32 = 2.0;
    pub const MINOR_BODY_MAX_VIEW_FRACTION: f32 = 0.85;
    /// Dimensionless display-space radius multiplier for moons in adaptive mode.
    const ADAPTIVE_MOON_RADIUS_FACTOR: f32 = 0.80;

    const ADAPTIVE_ZOOM_WAYPOINTS: [(f32, f32); 10] = [
        (180.0, 0.0),
        (130.0, 0.01),
        (95.0, 0.03),
        (70.0, 0.07),
        (52.0, 0.14),
        (38.0, 0.25),
        (28.0, 0.40),
        (22.0, 0.58),
        (18.0, 0.76),
        (16.0, 0.90),
    ];

    pub fn mode(self) -> ScaleMode {
        self.mode
    }

    pub fn blend(self) -> f32 {
        self.blend
    }

    pub fn adaptive_context_spacing_scale(self) -> f32 {
        self.adaptive_context_spacing_scale
    }

    pub(crate) fn advance_adaptive_context_spacing_scale(
        &mut self,
        delta_seconds: f32,
        target_scale: f32,
    ) {
        let target = target_scale.clamp(1.0, 16.0);
        let amount = 1.0 - (-STANDARD_SCALE_BLEND_RATE * delta_seconds.max(0.0)).exp();
        self.adaptive_context_spacing_scale +=
            (target - self.adaptive_context_spacing_scale) * amount;
        if (target - self.adaptive_context_spacing_scale).abs() < 1.0e-4 {
            self.adaptive_context_spacing_scale = target;
        }
    }

    /// Preserve body size near the view center while the rest of the scene moves toward scale.
    pub fn body_radius_blend(
        self,
        body_position: Vec3,
        camera_position: Vec3,
        view_direction: Vec3,
        tan_half_fov: f32,
    ) -> f32 {
        if self.mode != ScaleMode::Adaptive || self.blend <= 0.0 {
            return self.blend;
        }
        let view_direction = view_direction.try_normalize().unwrap_or(Vec3::NEG_Y);
        let to_body = body_position - camera_position;
        let depth = to_body.dot(view_direction);
        if depth <= 0.0 || !depth.is_finite() {
            return self.blend;
        }

        let perpendicular_distance = (to_body - view_direction * depth).length();
        let normalized_screen_offset = perpendicular_distance / (depth * tan_half_fov);
        let locality = 1.0 - smoothstep((normalized_screen_offset - 0.08) / (0.35 - 0.08));
        self.blend * (1.0 - locality)
    }

    /// Scale used to frame a body as it becomes the focus of navigation.
    pub fn focus_radius_blend(self) -> f32 {
        if self.mode == ScaleMode::Physical {
            1.0
        } else {
            0.0
        }
    }

    pub fn cycle_mode(&mut self) -> ScaleMode {
        self.mode = match self.mode {
            ScaleMode::Adaptive => ScaleMode::Presentation,
            ScaleMode::Presentation => ScaleMode::Physical,
            ScaleMode::Physical => ScaleMode::Adaptive,
        };
        self.mode
    }

    pub(crate) fn set_mode(&mut self, mode: ScaleMode) {
        self.mode = mode;
    }

    /// Smooth the render-only scale toward the profile selected by camera zoom or mode.
    pub fn advance(&mut self, delta_seconds: f32, camera_distance: f32, minor_zoom_active: bool) {
        let target = match self.mode {
            ScaleMode::Adaptive if minor_zoom_active => {
                Self::minor_focus_adaptive_blend(camera_distance)
            }
            ScaleMode::Adaptive => Self::adaptive_blend(camera_distance),
            ScaleMode::Presentation => 0.0,
            ScaleMode::Physical => 1.0,
        };
        let blend_rate = if minor_zoom_active {
            MINOR_FOCUS_SCALE_BLEND_RATE
        } else {
            STANDARD_SCALE_BLEND_RATE
        };
        let amount = 1.0 - (-blend_rate * delta_seconds.max(0.0)).exp();
        self.blend += (target - self.blend) * amount;
        if (target - self.blend).abs() < 1.0e-5 {
            self.blend = target;
        }
    }

    /// Map current presentation-space camera distance to physical-scale blend.
    pub fn adaptive_blend(camera_distance: f32) -> f32 {
        if camera_distance >= Self::ADAPTIVE_ZOOM_WAYPOINTS[0].0 {
            return 0.0;
        }
        let (physical_blend_start_distance, physical_blend_start) =
            Self::ADAPTIVE_ZOOM_WAYPOINTS[9];
        if camera_distance <= FULL_PHYSICAL_BLEND_DISTANCE {
            return 1.0;
        }
        if camera_distance <= physical_blend_start_distance {
            let amount = (physical_blend_start_distance / camera_distance.max(1.0e-30)).ln()
                / (physical_blend_start_distance / FULL_PHYSICAL_BLEND_DISTANCE).ln();
            return physical_blend_start + (1.0 - physical_blend_start) * smoothstep(amount);
        }

        for pair in Self::ADAPTIVE_ZOOM_WAYPOINTS.windows(2) {
            let (far_distance, far_blend) = pair[0];
            let (near_distance, near_blend) = pair[1];
            if camera_distance <= far_distance && camera_distance >= near_distance {
                let amount =
                    (far_distance / camera_distance).ln() / (far_distance / near_distance).ln();
                return far_blend + (near_blend - far_blend) * smoothstep(amount);
            }
        }
        0.0
    }

    fn minor_focus_adaptive_blend(camera_distance: f32) -> f32 {
        if !camera_distance.is_finite() || camera_distance >= MINOR_FOCUS_FULL_ADAPTIVE_DISTANCE {
            return 0.0;
        }
        if camera_distance <= FULL_PHYSICAL_BLEND_DISTANCE {
            return 1.0;
        }
        let amount = (camera_distance / FULL_PHYSICAL_BLEND_DISTANCE).ln()
            / (MINOR_FOCUS_FULL_ADAPTIVE_DISTANCE / FULL_PHYSICAL_BLEND_DISTANCE).ln();
        1.0 - smoothstep(amount)
    }

    /// Maps a parent-relative offset to display space while preserving its direction.
    ///
    /// Adaptive planetary lanes use a compact `20.5 × (r / 1 AU)^0.43` mapping, which keeps
    /// the overview compact while giving distant orbits more separation. Presentation mode
    /// uses `14 × ln(1 + r / 0.3 AU)`. Moon lanes remain parent-relative and start beyond
    /// the displayed parent and moon radii. Paths and positions share a map.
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
                if self.mode == ScaleMode::Adaptive {
                    ADAPTIVE_PLANET_ORBIT_REFERENCE_DISPLAY_DISTANCE
                        * (distance_m / ADAPTIVE_PLANET_ORBIT_REFERENCE_DISTANCE_M)
                            .powf(ADAPTIVE_PLANET_ORBIT_EXPONENT)
                } else {
                    PLANET_ORBIT_LOG_SCALE
                        * (distance_m / PLANET_ORBIT_REFERENCE_DISTANCE_M).ln_1p()
                }
            }
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {
                f64::from(parent_display_radius)
                    + f64::from(body_display_radius)
                    + MOON_ORBIT_CLEARANCE
                    + MOON_ORBIT_LOG_SCALE * (distance_m / MOON_ORBIT_REFERENCE_DISTANCE_M).ln_1p()
            }
        };
        // Maps physical orbital offsets in meters to system-scene display units (display units/meter).
        let factor = display_distance / distance_m;
        Vec3::new(
            (physical_offset_m.x_m * factor) as f32,
            (physical_offset_m.y_m * factor) as f32,
            (physical_offset_m.z_m * factor) as f32,
        )
    }

    /// Blend the established presentation mapping with a shared linear physical mapping.
    pub fn map_orbital_offset_blended(
        self,
        physical_offset_m: OrbitalPosition,
        body_kind: BodyKind,
        parent_presentation_radius: f32,
        body_presentation_radius: f32,
        blend: f32,
    ) -> Vec3 {
        if blend <= 0.0 {
            return self.map_orbital_offset(
                physical_offset_m,
                body_kind,
                parent_presentation_radius,
                body_presentation_radius,
            );
        }

        let presentation = self.map_orbital_offset(
            physical_offset_m,
            body_kind,
            parent_presentation_radius,
            body_presentation_radius,
        );
        let physical = Vec3::new(
            (physical_offset_m.x_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
            (physical_offset_m.y_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
            (physical_offset_m.z_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
        );
        presentation.lerp(physical, blend.clamp(0.0, 1.0))
    }

    /// Uniformly expands a stylized moon orbit when its host's displayed ring would overlap it.
    /// The physical orbit is unchanged; the correction naturally vanishes in physical scale.
    pub(crate) fn ring_clearance_orbit_scale(
        self,
        orbit: OrbitElements,
        body_kind: BodyKind,
        parent_display_radius: f32,
        body_display_radius: f32,
        ring_outer_display_radius: f32,
        blend: f32,
    ) -> f32 {
        if !matches!(body_kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
            || !ring_outer_display_radius.is_finite()
            || ring_outer_display_radius <= 0.0
        {
            return 1.0;
        }

        let blend = blend.clamp(0.0, 1.0);
        if blend >= 1.0 {
            return 1.0;
        }
        let periapsis_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
        if !periapsis_m.is_finite() || periapsis_m <= 0.0 {
            return 1.0;
        }
        let mapped_periapsis = self
            .map_orbital_offset_blended(
                OrbitalPosition {
                    x_m: periapsis_m,
                    y_m: 0.0,
                    z_m: 0.0,
                },
                body_kind,
                parent_display_radius,
                body_display_radius,
                blend,
            )
            .length();
        if !mapped_periapsis.is_finite() || mapped_periapsis <= 0.0 {
            return 1.0;
        }

        let visible_gap = MOON_ORBIT_CLEARANCE as f32 * (1.0 - blend);
        let required_periapsis =
            ring_outer_display_radius + body_display_radius.max(0.0) + visible_gap;
        // Dimensionless display-space multiplier: both distances are system-scene display units.
        let scale = required_periapsis / mapped_periapsis;
        if scale.is_finite() {
            scale.max(1.0)
        } else {
            1.0
        }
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
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {
                0.12 + 0.03 * (physical_radius_m / EARTH_RADIUS_M).ln_1p()
            }
        };
        scaled_radius as f32
    }

    pub fn map_body_radius_blended(
        self,
        physical_radius_m: f64,
        kind: BodyKind,
        blend: f32,
    ) -> f32 {
        let mut presentation = self.map_body_radius(physical_radius_m, kind);
        if self.mode == ScaleMode::Adaptive
            && matches!(
                kind,
                BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
            )
        {
            presentation *= Self::ADAPTIVE_MOON_RADIUS_FACTOR;
        }
        if blend <= 0.0 {
            return presentation;
        }
        let physical = (physical_radius_m / Self::METERS_PER_DISPLAY_UNIT
            * Self::PHYSICAL_RADIUS_MULTIPLIER) as f32;
        let amount = blend.clamp(0.0, 1.0);
        (presentation.ln() + (physical.ln() - presentation.ln()) * amount).exp()
    }

    /// Maximum viewport-height fraction allowed for a zoom target of this physical size.
    pub fn max_zoom_view_fraction(self, kind: BodyKind, physical_radius_m: f64) -> f32 {
        if kind == BodyKind::Star {
            return Self::STAR_MAX_VIEW_FRACTION;
        }
        if matches!(kind, BodyKind::GasGiant) {
            return Self::GAS_GIANT_MAX_VIEW_FRACTION;
        }

        let small_radius_m = 0.2 * EARTH_RADIUS_M;
        if physical_radius_m <= small_radius_m {
            return Self::MINOR_BODY_MAX_VIEW_FRACTION;
        }
        if physical_radius_m >= EARTH_RADIUS_M {
            return Self::MAJOR_PLANET_MAX_VIEW_FRACTION;
        }

        let size_amount =
            ((physical_radius_m - small_radius_m) / (EARTH_RADIUS_M - small_radius_m)) as f32;
        Self::MINOR_BODY_MAX_VIEW_FRACTION
            + (Self::MAJOR_PLANET_MAX_VIEW_FRACTION - Self::MINOR_BODY_MAX_VIEW_FRACTION)
                * smoothstep(size_amount)
    }
}

fn smoothstep(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::OrbitElements;

    #[test]
    fn planetary_distance_mapping_is_monotonic_and_preserves_direction() {
        let scale = DisplayScale::default();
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
        let scale = DisplayScale::default();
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
        let scale = DisplayScale::default();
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
            mean_motion_override_rad_s: None,
        };
        let period_s = orbit.period_s(1.0e20, 1.0e15);
        let animated = orbit
            .position_at_seconds(1.0e20, 1.0e15, period_s * 0.25)
            .unwrap();
        let path = orbit
            .position_at_mean_anomaly(std::f64::consts::FRAC_PI_2)
            .unwrap();
        let scale = DisplayScale::default();
        let animated_display = scale.map_orbital_offset(animated, BodyKind::RockyPlanet, 0.0, 0.4);
        let path_display = scale.map_orbital_offset(path, BodyKind::RockyPlanet, 0.0, 0.4);

        assert!((animated_display - path_display).length() < 1.0e-5);
    }
}
