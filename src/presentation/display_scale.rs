use bevy::prelude::{Resource, Vec3};

mod orbital_mapping;
use serde::{Deserialize, Serialize};

use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, EARTH_RADIUS_M, OrbitElements, OrbitalPosition, SOLAR_RADIUS_M,
};

pub(super) const PLANET_ORBIT_REFERENCE_DISTANCE_M: f64 = 0.3 * ASTRONOMICAL_UNIT_M;
/// Presentation-mode logarithmic orbit coefficient, in system-scene display units.
pub(super) const PLANET_ORBIT_LOG_SCALE: f64 = 14.0;
pub(super) const ADAPTIVE_PLANET_ORBIT_REFERENCE_DISTANCE_M: f64 = ASTRONOMICAL_UNIT_M;
/// Adaptive mapped distance in system-scene display units at the reference AU.
pub(super) const ADAPTIVE_PLANET_ORBIT_REFERENCE_DISPLAY_DISTANCE: f64 = 20.5;
pub(super) const ADAPTIVE_PLANET_ORBIT_EXPONENT: f64 = 0.43;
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
    /// Dimensionless display exaggeration applied to a minor moon radius after meters are mapped
    /// into system-scene display units. It keeps minor-moon size ordering while fitting host-local
    /// orbital lanes much more closely than the major-body presentation profile.
    pub const MINOR_MOON_PRESENTATION_RADIUS_MULTIPLIER: f64 = 50.0;
    /// Matches the gas-giant close-up crop for detailed stellar surface views.
    pub const STAR_MAX_VIEW_FRACTION: f32 = 2.0;
    /// Minimum brown-dwarf display radius in system-scene display units.
    pub const BROWN_DWARF_PRESENTATION_RADIUS_MIN: f64 = 0.70;
    /// Display units per natural-log Jupiter-radius increment above the brown-dwarf floor.
    pub const BROWN_DWARF_PRESENTATION_RADIUS_LOG_SLOPE: f64 = 0.02;
    /// Jupiter reference radius used by the brown-dwarf presentation mapping, in meters.
    pub const BROWN_DWARF_REFERENCE_RADIUS_M: f64 = 69_911_000.0;
    /// Minimum white-dwarf display radius in system-scene display units.
    pub const WHITE_DWARF_PRESENTATION_RADIUS_MIN: f64 = 0.34;
    /// Display units per natural-log Earth-radius increment above the white-dwarf floor.
    pub const WHITE_DWARF_PRESENTATION_RADIUS_LOG_SLOPE: f64 = 0.025;
    /// Minimum neutron-star display radius in system-scene display units.
    pub const NEUTRON_STAR_PRESENTATION_RADIUS_MIN: f64 = 0.15;
    /// Display units per natural-log 10-km-radius increment above the neutron-star floor.
    pub const NEUTRON_STAR_PRESENTATION_RADIUS_LOG_SLOPE: f64 = 0.01;
    /// Camera-distance floor in system-scene display units for focused compact-object surfaces.
    pub const MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS: f32 = 1.0e-12;
    pub const MAJOR_PLANET_MAX_VIEW_FRACTION: f32 = 0.75;
    /// Gas-giant close views crop the opaque cloud-top sphere while keeping the camera outside it.
    pub const GAS_GIANT_MAX_VIEW_FRACTION: f32 = 2.0;
    pub const MINOR_BODY_MAX_VIEW_FRACTION: f32 = 0.85;
    /// Dimensionless display-space radius multiplier for moons in adaptive mode.
    const ADAPTIVE_MOON_RADIUS_FACTOR: f32 = 0.80;
    /// Maps ln(1 + radius_m / SOLAR_RADIUS_M) to display radius; the solar-radius anchor stays fixed.
    /// The ratio is dimensionless and the slope is display units per natural-log solar radius.
    const STAR_RADIUS_DISPLAY_BASE: f64 = 0.915_342_640_972_002_7;
    const STAR_RADIUS_DISPLAY_LOG_SLOPE: f64 = 0.13;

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
        let minor_focus_zoom_range = minor_zoom_active.then_some((
            MINOR_FOCUS_FULL_ADAPTIVE_DISTANCE,
            FULL_PHYSICAL_BLEND_DISTANCE,
        ));
        self.advance_with_minor_focus_zoom_range(
            delta_seconds,
            camera_distance,
            minor_focus_zoom_range,
        );
    }

    pub(crate) fn advance_with_minor_focus_zoom_range(
        &mut self,
        delta_seconds: f32,
        camera_distance: f32,
        minor_focus_zoom_range: Option<(f32, f32)>,
    ) {
        let minor_zoom_active = minor_focus_zoom_range.is_some();
        let target = match self.mode {
            ScaleMode::Adaptive
                if let Some((start_distance, minimum_distance)) = minor_focus_zoom_range =>
            {
                Self::minor_focus_adaptive_blend(camera_distance, start_distance, minimum_distance)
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

    fn minor_focus_adaptive_blend(
        camera_distance: f32,
        start_distance: f32,
        minimum_distance: f32,
    ) -> f32 {
        if !camera_distance.is_finite()
            || !start_distance.is_finite()
            || !minimum_distance.is_finite()
            || start_distance <= minimum_distance
            || minimum_distance <= 0.0
            || camera_distance >= start_distance
        {
            return 0.0;
        }
        if camera_distance <= minimum_distance {
            return 1.0;
        }
        (start_distance / camera_distance).ln() / (start_distance / minimum_distance).ln()
    }

    /// Exaggerates body size by class, keeping moons visually distinct from planets.
    pub fn map_body_radius(self, physical_radius_m: f64, kind: BodyKind) -> f32 {
        if !physical_radius_m.is_finite() || physical_radius_m < 0.0 {
            return f32::NAN;
        }

        let scaled_radius = match kind {
            BodyKind::Star | BodyKind::BlackHole => {
                Self::STAR_RADIUS_DISPLAY_BASE
                    + Self::STAR_RADIUS_DISPLAY_LOG_SLOPE
                        * (physical_radius_m / SOLAR_RADIUS_M).ln_1p()
            }
            BodyKind::BrownDwarf => {
                Self::BROWN_DWARF_PRESENTATION_RADIUS_MIN
                    + Self::BROWN_DWARF_PRESENTATION_RADIUS_LOG_SLOPE
                        * (physical_radius_m / Self::BROWN_DWARF_REFERENCE_RADIUS_M).ln_1p()
            }
            BodyKind::WhiteDwarf => {
                Self::WHITE_DWARF_PRESENTATION_RADIUS_MIN
                    + Self::WHITE_DWARF_PRESENTATION_RADIUS_LOG_SLOPE
                        * (physical_radius_m / EARTH_RADIUS_M).ln_1p()
            }
            BodyKind::NeutronStar => {
                Self::NEUTRON_STAR_PRESENTATION_RADIUS_MIN
                    + Self::NEUTRON_STAR_PRESENTATION_RADIUS_LOG_SLOPE
                        * (physical_radius_m / 10_000.0).ln_1p()
            }
            BodyKind::RockyPlanet => 0.36 + 0.14 * (physical_radius_m / EARTH_RADIUS_M).ln_1p(),
            BodyKind::GasGiant => 0.55 + 0.15 * (physical_radius_m / EARTH_RADIUS_M).ln_1p(),
            BodyKind::MinorMoon if self.mode == ScaleMode::Presentation => {
                physical_radius_m / Self::METERS_PER_DISPLAY_UNIT
                    * Self::MINOR_MOON_PRESENTATION_RADIUS_MULTIPLIER
            }
            BodyKind::MinorMoon => 0.12 + 0.03 * (physical_radius_m / EARTH_RADIUS_M).ln_1p(),
            BodyKind::RockyMoon | BodyKind::IcyMoon => {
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
        if kind.is_system_center() {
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
    fn minor_moon_display_radius_is_monotonic_and_fits_host_local_scale() {
        let mut scale = DisplayScale::default();
        scale.set_mode(ScaleMode::Presentation);
        let small = scale.map_body_radius(3_000.0, BodyKind::MinorMoon);
        let large = scale.map_body_radius(30_000.0, BodyKind::MinorMoon);

        assert!(large > small);
        assert!(large < 0.001);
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
