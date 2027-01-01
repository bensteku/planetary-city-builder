use bevy::prelude::{Resource, Vec3};

mod mode_transition;
mod orbital_mapping;
use mode_transition::ScaleModeTransition;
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
const ADAPTIVE_CONTEXT_SPACING_BLEND_RATE: f32 = 8.0;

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
    preferred_mode: ScaleMode,
    adaptive_forced: bool,
    mode_weights: [f32; 3],
    adaptive_blend: f32,
    mode_transition: Option<ScaleModeTransition>,
    adaptive_context_spacing_scale: f32,
}

impl Default for DisplayScale {
    fn default() -> Self {
        Self {
            mode: ScaleMode::Adaptive,
            preferred_mode: ScaleMode::Adaptive,
            adaptive_forced: false,
            mode_weights: [1.0, 0.0, 0.0],
            adaptive_blend: 0.0,
            mode_transition: None,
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

    pub fn preferred_mode(self) -> ScaleMode {
        self.preferred_mode
    }

    pub fn adaptive_forced(self) -> bool {
        self.adaptive_forced
    }

    pub fn blend(self) -> f32 {
        self.profile_weights()[2]
    }

    pub fn mode_transition_progress(self) -> Option<f32> {
        self.mode_transition.map(ScaleModeTransition::progress)
    }

    pub(crate) fn mode_weight(self, mode: ScaleMode) -> f32 {
        self.mode_weights[match mode {
            ScaleMode::Adaptive => 0,
            ScaleMode::Presentation => 1,
            ScaleMode::Physical => 2,
        }]
    }

    pub(crate) fn profile_weights(self) -> [f32; 3] {
        let adaptive_mode_weight = self.mode_weights[0];
        [
            adaptive_mode_weight * (1.0 - self.adaptive_blend),
            self.mode_weights[1],
            self.mode_weights[2] + adaptive_mode_weight * self.adaptive_blend,
        ]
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
        let amount = 1.0 - (-ADAPTIVE_CONTEXT_SPACING_BLEND_RATE * delta_seconds.max(0.0)).exp();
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
        let explicit_physical_weight = self.mode_weight(ScaleMode::Physical);
        let adaptive_physical_weight = self.mode_weight(ScaleMode::Adaptive) * self.adaptive_blend;
        if adaptive_physical_weight <= 0.0 {
            return explicit_physical_weight;
        }
        let view_direction = view_direction.try_normalize().unwrap_or(Vec3::NEG_Y);
        let to_body = body_position - camera_position;
        let depth = to_body.dot(view_direction);
        if depth <= 0.0 || !depth.is_finite() {
            return explicit_physical_weight + adaptive_physical_weight;
        }

        let perpendicular_distance = (to_body - view_direction * depth).length();
        let normalized_screen_offset = perpendicular_distance / (depth * tan_half_fov);
        let locality = 1.0 - smoothstep((normalized_screen_offset - 0.08) / (0.35 - 0.08));
        explicit_physical_weight + adaptive_physical_weight * (1.0 - locality)
    }

    /// Scale used to frame a body as it becomes the focus of navigation.
    pub fn focus_radius_blend(self) -> f32 {
        self.mode_weight(ScaleMode::Physical)
    }

    /// Exaggerates body size by class, keeping moons visually distinct from planets.
    pub fn map_body_radius(self, physical_radius_m: f64, kind: BodyKind) -> f32 {
        if !physical_radius_m.is_finite() || physical_radius_m < 0.0 {
            return f32::NAN;
        }

        let adaptive = self.map_body_radius_for_mode(physical_radius_m, kind, ScaleMode::Adaptive);
        let presentation =
            self.map_body_radius_for_mode(physical_radius_m, kind, ScaleMode::Presentation);
        let adaptive_weight = self.mode_weights[0];
        let presentation_weight = self.mode_weights[1];
        let mode_weight = adaptive_weight + presentation_weight;
        if mode_weight <= 1.0e-6 {
            return presentation;
        }
        let adaptive_weight = adaptive_weight / mode_weight;
        let presentation_weight = presentation_weight / mode_weight;
        (adaptive.ln() * adaptive_weight + presentation.ln() * presentation_weight).exp()
    }

    fn map_body_radius_for_mode(
        self,
        physical_radius_m: f64,
        kind: BodyKind,
        mode: ScaleMode,
    ) -> f32 {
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
            BodyKind::MinorMoon if mode == ScaleMode::Presentation => {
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
        if !physical_radius_m.is_finite() || physical_radius_m < 0.0 {
            return f32::NAN;
        }
        let mut weights = self.profile_weights();
        if self.mode_transition.is_none() {
            weights = match self.mode {
                ScaleMode::Adaptive => [1.0 - blend.clamp(0.0, 1.0), 0.0, blend.clamp(0.0, 1.0)],
                ScaleMode::Presentation => {
                    [0.0, 1.0 - blend.clamp(0.0, 1.0), blend.clamp(0.0, 1.0)]
                }
                ScaleMode::Physical => [0.0, 0.0, 1.0],
            };
        }
        let mut adaptive =
            self.map_body_radius_for_mode(physical_radius_m, kind, ScaleMode::Adaptive);
        if matches!(
            kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        ) {
            adaptive *= Self::ADAPTIVE_MOON_RADIUS_FACTOR;
        }
        let presentation =
            self.map_body_radius_for_mode(physical_radius_m, kind, ScaleMode::Presentation);
        let physical = (physical_radius_m / Self::METERS_PER_DISPLAY_UNIT
            * Self::PHYSICAL_RADIUS_MULTIPLIER) as f32;
        weighted_geometric_radius([adaptive, presentation, physical], weights)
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

fn weighted_geometric_radius(radii: [f32; 3], weights: [f32; 3]) -> f32 {
    let mut log_radius = 0.0;
    for (radius, weight) in radii.into_iter().zip(weights) {
        if weight <= 0.0 {
            continue;
        }
        if !radius.is_finite() || radius <= 0.0 {
            return 0.0;
        }
        log_radius += radius.ln() * weight;
    }
    log_radius.exp()
}

fn smoothstep(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests;
