use super::*;
use bevy::prelude::Vec3;

impl DisplayScale {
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
        self.map_orbital_offset_blended(
            physical_offset_m,
            body_kind,
            parent_display_radius,
            body_display_radius,
            self.blend(),
        )
    }

    fn map_orbital_offset_for_mode(
        self,
        physical_offset_m: OrbitalPosition,
        body_kind: BodyKind,
        parent_display_radius: f32,
        body_display_radius: f32,
        mode: ScaleMode,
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
            BodyKind::Star
            | BodyKind::BrownDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::BlackHole => 0.0,
            BodyKind::RockyPlanet | BodyKind::GasGiant => {
                if mode == ScaleMode::Adaptive {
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
        let weights = if self.mode_transition.is_some() {
            self.profile_weights()
        } else {
            match self.mode {
                ScaleMode::Adaptive => [1.0 - blend.clamp(0.0, 1.0), 0.0, blend.clamp(0.0, 1.0)],
                ScaleMode::Presentation => {
                    [0.0, 1.0 - blend.clamp(0.0, 1.0), blend.clamp(0.0, 1.0)]
                }
                ScaleMode::Physical => [0.0, 0.0, 1.0],
            }
        };
        let adaptive = self.map_orbital_offset_for_mode(
            physical_offset_m,
            body_kind,
            parent_presentation_radius,
            body_presentation_radius,
            ScaleMode::Adaptive,
        );
        let physical = Vec3::new(
            (physical_offset_m.x_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
            (physical_offset_m.y_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
            (physical_offset_m.z_m / Self::METERS_PER_DISPLAY_UNIT) as f32,
        );
        let presentation = self.map_orbital_offset_for_mode(
            physical_offset_m,
            body_kind,
            parent_presentation_radius,
            body_presentation_radius,
            ScaleMode::Presentation,
        );
        adaptive * weights[0] + presentation * weights[1] + physical * weights[2]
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
}
