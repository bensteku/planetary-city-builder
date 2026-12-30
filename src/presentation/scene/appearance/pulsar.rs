use super::seed::AppearanceRandom;
use crate::universe::{BodyKind, BodyRecord};
use bevy::math::{DQuat, DVec3};

const PULSAR_PROFILE_SEED_SALT: u64 = 0xa54f_f53a_5f1d_36f1;
const BEAM_CLEARANCE_MARGIN_RAD: f64 = 12.0_f64.to_radians();
const MAX_PRESENTATION_SPIN_AXIS_TILT_RAD: f64 = 20.0_f64.to_radians();
const MIN_BEAM_HALF_ANGLE_RAD: f64 = 4.0_f64.to_radians();
const MAX_BEAM_HALF_ANGLE_RAD: f64 = 12.0_f64.to_radians();
const MIN_MAGNETIC_OBLIQUITY_RAD: f64 = 18.0_f64.to_radians();
const MAX_MAGNETIC_OBLIQUITY_RAD: f64 = 55.0_f64.to_radians();
const MIN_HOTSPOT_RADIUS_RAD: f64 = 10.0_f64.to_radians();
const MAX_HOTSPOT_RADIUS_RAD: f64 = 22.0_f64.to_radians();
const MIN_PRESENTATION_SPIN_PERIOD_S: f64 = 32.0;
const MAX_PRESENTATION_SPIN_PERIOD_S: f64 = 80.0;
/// Maximum rendered beam extent, in system-scene display units.
pub(in crate::presentation::scene) const MAX_PULSAR_BEAM_LENGTH_DISPLAY_UNITS: f32 = 20_000.0;

/// Seeded visual pulsar geometry. These values never modify the body's physical spin or orbit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct NeutronStarPulsarProfile {
    pub(in crate::presentation) spin_axis_system: DVec3,
    pub(in crate::presentation) magnetic_axis_system_at_epoch: DVec3,
    pub(in crate::presentation) spin_axis_tilt_rad: f64,
    pub(in crate::presentation) magnetic_obliquity_rad: f64,
    pub(in crate::presentation) beam_half_angle_rad: f64,
    pub(in crate::presentation) hotspot_angular_radius_rad: f64,
    pub(in crate::presentation) hotspot_strengths: [f32; 2],
    pub(in crate::presentation) hotspot_halo_strengths: [f32; 2],
    pub(in crate::presentation) hotspot_shape_elongations: [f32; 2],
    pub(in crate::presentation) hotspot_shape_orientations_rad: [f32; 2],
    pub(in crate::presentation) presentation_spin_period_simulation_s: f64,
    pub(in crate::presentation) presentation_spin_direction: f64,
    pub(in crate::presentation) maximum_planetary_inclination_rad: f64,
    pub(in crate::presentation) beam_clearance_margin_rad: f64,
    pub(in crate::presentation) minimum_beam_plane_clearance_rad: f64,
    pub(in crate::presentation) beam_geometry_safe: bool,
    /// Persistent low or high beam visibility selected once from the system seed.
    pub(in crate::presentation) beam_visibility_strength: f32,
    /// Maximum propagation delay as a fraction of one presentation spin period.
    pub(in crate::presentation) beam_max_phase_delay_periods: f64,
    /// Bounded angular motion as a fraction of the beam half-angle.
    pub(in crate::presentation) beam_irregularity_fraction: f32,
    /// Seeded multiplier on the system-relative display-space beam envelope.
    pub(in crate::presentation) beam_length_multiplier: f32,
    /// Stable phase offset for the rendered beam wave.
    pub(in crate::presentation) beam_phase_offset_rad: f64,
}

impl NeutronStarPulsarProfile {
    pub(in crate::presentation) fn from_seed(
        profile_seed: u64,
        maximum_planetary_inclination_rad: f64,
    ) -> Self {
        let maximum_planetary_inclination_rad = if maximum_planetary_inclination_rad.is_finite() {
            maximum_planetary_inclination_rad.clamp(0.0, std::f64::consts::FRAC_PI_2)
        } else {
            0.0
        };
        let mut random = AppearanceRandom(profile_seed ^ PULSAR_PROFILE_SEED_SALT);
        let available_tilt_budget = (std::f64::consts::FRAC_PI_2
            - BEAM_CLEARANCE_MARGIN_RAD
            - maximum_planetary_inclination_rad)
            .max(0.0);
        let half_angle_max = MAX_BEAM_HALF_ANGLE_RAD.min(available_tilt_budget * 0.28);
        let beam_half_angle_rad = random_range_f64(
            &mut random,
            MIN_BEAM_HALF_ANGLE_RAD.min(half_angle_max),
            half_angle_max,
        );
        let remaining_budget = (available_tilt_budget - beam_half_angle_rad).max(0.0);
        let spin_axis_tilt_max = MAX_PRESENTATION_SPIN_AXIS_TILT_RAD
            .min(remaining_budget * 0.25)
            .max(0.0);
        let spin_axis_tilt_rad = random_range_f64(&mut random, 0.0, spin_axis_tilt_max);
        let obliquity_max =
            MAX_MAGNETIC_OBLIQUITY_RAD.min((remaining_budget - spin_axis_tilt_rad).max(0.0));
        let magnetic_obliquity_rad = random_range_f64(
            &mut random,
            MIN_MAGNETIC_OBLIQUITY_RAD.min(obliquity_max),
            obliquity_max,
        );

        let spin_azimuth_rad = random_range_f64(&mut random, 0.0, std::f64::consts::TAU);
        let spin_axis_system = DVec3::new(
            spin_axis_tilt_rad.sin() * spin_azimuth_rad.cos(),
            spin_axis_tilt_rad.sin() * spin_azimuth_rad.sin(),
            spin_axis_tilt_rad.cos(),
        );
        let reference_axis = if spin_axis_system.dot(DVec3::Z).abs() > 0.88 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let tangent_a = spin_axis_system.cross(reference_axis).normalize();
        let tangent_b = spin_axis_system.cross(tangent_a).normalize();
        let magnetic_azimuth_rad = random_range_f64(&mut random, 0.0, std::f64::consts::TAU);
        let magnetic_tangent =
            tangent_a * magnetic_azimuth_rad.cos() + tangent_b * magnetic_azimuth_rad.sin();
        let magnetic_axis_system_at_epoch = (spin_axis_system * magnetic_obliquity_rad.cos()
            + magnetic_tangent * magnetic_obliquity_rad.sin())
        .normalize();

        let hotspot_angular_radius_rad =
            (beam_half_angle_rad * 1.65).clamp(MIN_HOTSPOT_RADIUS_RAD, MAX_HOTSPOT_RADIUS_RAD);
        let period = random_range_f64(
            &mut random,
            MIN_PRESENTATION_SPIN_PERIOD_S,
            MAX_PRESENTATION_SPIN_PERIOD_S,
        );
        let presentation_spin_direction = if random.next_u64() & 1 == 0 {
            -1.0
        } else {
            1.0
        };
        let minimum_beam_plane_clearance_rad = std::f64::consts::FRAC_PI_2
            - maximum_planetary_inclination_rad
            - spin_axis_tilt_rad
            - magnetic_obliquity_rad
            - beam_half_angle_rad;
        let beam_geometry_safe =
            minimum_beam_plane_clearance_rad >= BEAM_CLEARANCE_MARGIN_RAD - 1.0e-12;
        // A quarter of seeded profiles get the brighter beam treatment; the remaining
        // three quarters retain faint but visible magnetic traces.
        let beam_visibility_strength = if random.next_u64() & 3 == 0 {
            random_range_f64(&mut random, 0.58, 0.92) as f32
        } else {
            random_range_f64(&mut random, 0.075, 0.22) as f32
        };
        let beam_max_phase_delay_periods = random_range_f64(&mut random, 0.32, 0.58);
        let beam_irregularity_fraction = random_range_f64(&mut random, 0.035, 0.095) as f32;
        let beam_length_multiplier = random_range_f64(&mut random, 2.6, 3.7) as f32;
        let beam_phase_offset_rad = random_range_f64(&mut random, 0.0, std::f64::consts::TAU);

        Self {
            spin_axis_system,
            magnetic_axis_system_at_epoch,
            spin_axis_tilt_rad,
            magnetic_obliquity_rad,
            beam_half_angle_rad,
            hotspot_angular_radius_rad,
            hotspot_strengths: [
                random_range_f64(&mut random, 0.92, 1.28) as f32,
                random_range_f64(&mut random, 0.92, 1.28) as f32,
            ],
            hotspot_halo_strengths: [
                random_range_f64(&mut random, 0.68, 0.96) as f32,
                random_range_f64(&mut random, 0.68, 0.96) as f32,
            ],
            hotspot_shape_elongations: [
                random_range_f64(&mut random, 0.10, 0.34) as f32,
                random_range_f64(&mut random, 0.10, 0.34) as f32,
            ],
            hotspot_shape_orientations_rad: [
                random_range_f64(&mut random, 0.0, std::f64::consts::TAU) as f32,
                random_range_f64(&mut random, 0.0, std::f64::consts::TAU) as f32,
            ],
            presentation_spin_period_simulation_s: period,
            presentation_spin_direction,
            maximum_planetary_inclination_rad,
            beam_clearance_margin_rad: BEAM_CLEARANCE_MARGIN_RAD,
            minimum_beam_plane_clearance_rad,
            beam_geometry_safe,
            beam_visibility_strength,
            beam_max_phase_delay_periods,
            beam_irregularity_fraction,
            beam_length_multiplier,
            beam_phase_offset_rad,
        }
    }

    /// Returns the rendered extent in system-scene display units. The safe profile
    /// reaches beyond the mapped system; constrained geometry stays close to the star.
    pub(in crate::presentation) fn beam_length_display_units(
        self,
        system_pan_radius_display_units: f32,
        star_radius_display_units: f32,
    ) -> f32 {
        let star_floor = star_radius_display_units.max(0.15) * 16.0;
        if !self.beam_geometry_safe {
            return (star_radius_display_units.max(0.15) * 4.0).min(8.0);
        }
        (system_pan_radius_display_units.max(star_floor) * self.beam_length_multiplier)
            .clamp(star_floor, MAX_PULSAR_BEAM_LENGTH_DISPLAY_UNITS)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation::scene) fn magnetic_axis_at_elapsed_seconds(
        self,
        elapsed_seconds: f64,
    ) -> DVec3 {
        let rotation = self.presentation_orientation_at_elapsed_seconds(elapsed_seconds);
        (rotation * self.magnetic_axis_system_at_epoch).normalize()
    }

    pub(in crate::presentation::scene) fn presentation_orientation_at_elapsed_seconds(
        self,
        elapsed_seconds: f64,
    ) -> DQuat {
        let rotation_rate = std::f64::consts::TAU / self.presentation_spin_period_simulation_s
            * self.presentation_spin_direction;
        let phase = if elapsed_seconds.is_finite() {
            (elapsed_seconds.rem_euclid(self.presentation_spin_period_simulation_s) * rotation_rate)
                .rem_euclid(std::f64::consts::TAU)
        } else {
            0.0
        };
        DQuat::from_axis_angle(self.spin_axis_system, phase)
    }

    #[cfg(feature = "dev-control")]
    pub(in crate::presentation) fn hotspot_centers_at_elapsed_seconds(
        self,
        elapsed_seconds: f64,
    ) -> [DVec3; 2] {
        let north = self.magnetic_axis_at_elapsed_seconds(elapsed_seconds);
        [north, -north]
    }
}

pub(in crate::presentation::scene) fn maximum_planetary_inclination_rad<'a>(
    records: impl IntoIterator<Item = &'a BodyRecord>,
) -> f64 {
    records
        .into_iter()
        .filter(|record| matches!(record.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .filter_map(|record| record.orbit.map(|orbit| orbit.inclination_rad))
        .map(|inclination| {
            let inclination = inclination.clamp(0.0, std::f64::consts::PI);
            inclination.min(std::f64::consts::PI - inclination)
        })
        .fold(0.0_f64, f64::max)
}

fn random_range_f64(random: &mut AppearanceRandom, minimum: f64, maximum: f64) -> f64 {
    let unit = (random.next_u64() >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64));
    minimum + (maximum - minimum) * unit
}
