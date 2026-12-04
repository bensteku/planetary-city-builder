use super::{
    cloud_wind::{CloudWindSpeedMultiplier, GAS_FINE_CLOUD_ADVECTION_FACTOR},
    gas_giant::{MAX_GAS_GIANT_BANDS, MAX_GAS_GIANT_STORMS},
    surface::SurfaceAppearance,
};
use bevy::math::DVec3;
use bevy::prelude::{Vec3, Vec4};
use std::f64::consts::TAU;

const STORM_DRIFT_RATE_FRACTION: f64 = 0.70;
const STORM_CORE_RATE_FRACTION: f64 = 1.0;
const STORM_COLLAR_RATE_FRACTION: f64 = 1.35;
const STORM_EDGE_RATE_FRACTION: f64 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StormMotionUniforms {
    pub(in crate::presentation) centers: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) winds: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) phases: [Vec4; MAX_GAS_GIANT_STORMS],
}

impl Default for StormMotionUniforms {
    fn default() -> Self {
        Self {
            centers: [Vec4::ZERO; MAX_GAS_GIANT_STORMS],
            winds: [Vec4::ZERO; MAX_GAS_GIANT_STORMS],
            phases: [Vec4::ZERO; MAX_GAS_GIANT_STORMS],
        }
    }
}

pub(in crate::presentation) fn evaluate_storm_motion(
    appearance: &SurfaceAppearance,
    elapsed_seconds: f64,
    wind_multiplier: CloudWindSpeedMultiplier,
    body_radius_m: f64,
) -> StormMotionUniforms {
    let mut motion = StormMotionUniforms::default();
    if appearance.storm_count == 0
        || !elapsed_seconds.is_finite()
        || !body_radius_m.is_finite()
        || body_radius_m <= 0.0
    {
        return motion;
    }

    let wind_angular_rate = f64::from(appearance.cloud_wind_speed_m_s) / body_radius_m;
    if !wind_angular_rate.is_finite() {
        return motion;
    }

    for storm_index in 0..appearance.storm_count.min(MAX_GAS_GIANT_STORMS) {
        let feature = appearance.features[storm_index];
        let center = DVec3::new(
            f64::from(feature.x),
            f64::from(feature.y),
            f64::from(feature.z),
        );
        let center_length = center.length();
        if !center_length.is_finite() || center_length <= f64::EPSILON {
            continue;
        }
        let center = center / center_length;
        let ambient_rate = ambient_jet_rate_at_center(appearance, center.z);
        let drift_rate = STORM_DRIFT_RATE_FRACTION * ambient_rate;
        let latitude = center.z.asin();
        let relative_wind = f64::from(appearance.cloud_wind_speed_m_s)
            * latitude.cos()
            * (ambient_rate - drift_rate);
        if !relative_wind.is_finite() {
            continue;
        }
        let downstream_sign = if relative_wind > 0.0 {
            1.0
        } else if relative_wind < 0.0 {
            -1.0
        } else {
            0.0
        };
        let drift_phase =
            wind_multiplier.wrapped_bulk_phase(elapsed_seconds, wind_angular_rate, drift_rate, 0.0);
        let moving_center = rotate_center_about_spin_pole(center, drift_phase);

        let circulation_harmonic = f64::from(appearance.storm_flow_profiles[storm_index].x);
        let material_seeds = appearance.storm_material_seeds[storm_index];
        // Storm material was rotating at the slow bulk-wind rate, while the
        // visible cloud filaments use fine turnover and threefold advection.
        // Add that relative fine phase to bulk so storm structure moves at a
        // comparable game-time scale and remains continuous when W changes.
        let core_phase = wrapped_storm_material_phase(
            elapsed_seconds,
            wind_angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
            wind_multiplier,
            STORM_CORE_RATE_FRACTION * circulation_harmonic,
            appearance.cloud_fine_turnover_multiplier,
            f64::from(material_seeds.x),
        );
        let collar_phase = wrapped_storm_material_phase(
            elapsed_seconds,
            wind_angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
            wind_multiplier,
            STORM_COLLAR_RATE_FRACTION * circulation_harmonic,
            appearance.cloud_fine_turnover_multiplier,
            f64::from(material_seeds.y),
        );
        let edge_phase = wind_multiplier.wrapped_bulk_phase(
            elapsed_seconds,
            wind_angular_rate,
            STORM_EDGE_RATE_FRACTION * circulation_harmonic.abs(),
            f64::from(appearance.storm_edge_offsets[storm_index].w),
        );

        motion.centers[storm_index] = moving_center.extend(drift_rate as f32);
        motion.winds[storm_index] = Vec4::new(
            relative_wind as f32,
            smoothstep(5.0, 45.0, relative_wind.abs()) as f32,
            downstream_sign,
            0.0,
        );
        motion.phases[storm_index] = Vec4::new(
            core_phase as f32,
            collar_phase as f32,
            edge_phase as f32,
            0.0,
        );
    }

    motion
}

fn wrapped_storm_material_phase(
    elapsed_seconds: f64,
    wind_angular_rate: f64,
    wind_multiplier: CloudWindSpeedMultiplier,
    rate_multiplier: f64,
    fine_turnover_multiplier: f32,
    phase_offset_rad: f64,
) -> f64 {
    let bulk_phase = wind_multiplier.wrapped_bulk_phase(
        elapsed_seconds,
        wind_angular_rate,
        rate_multiplier,
        phase_offset_rad,
    );
    let fine_relative_phase = wind_multiplier.wrapped_fine_relative_phase(
        elapsed_seconds,
        wind_angular_rate,
        rate_multiplier,
        fine_turnover_multiplier,
    );
    (bulk_phase + fine_relative_phase).rem_euclid(TAU)
}

fn ambient_jet_rate_at_center(appearance: &SurfaceAppearance, center_z: f64) -> f64 {
    let band_frequency = f64::from(appearance.band_count);
    if !band_frequency.is_finite() || band_frequency <= 0.0 {
        return 1.0;
    }

    let latitude = center_z.clamp(-1.0, 1.0).asin();
    let lane_coordinate = (latitude * band_frequency / std::f64::consts::PI + 4.0)
        .clamp(0.0, (MAX_GAS_GIANT_BANDS - 1) as f64);
    let lower_lane = (lane_coordinate.floor() as usize).min(9);
    let upper_lane = (lower_lane + 1).min(9);
    let lane_fraction = lane_coordinate.fract();
    let lane_weight = smoothstep(0.30, 0.70, lane_fraction);
    let lower_rate = f64::from(appearance.jet_speed_multipliers[lower_lane]);
    let upper_rate = f64::from(appearance.jet_speed_multipliers[upper_lane]);
    let generated_rate = lower_rate + (upper_rate - lower_rate) * lane_weight;
    let shear = f64::from(appearance.cloud_wind_shear)
        * (latitude * band_frequency + std::f64::consts::FRAC_PI_2).sin();
    let polar_activity = 1.0 - smoothstep(0.82, 0.985, center_z.abs());
    1.0 + (generated_rate + shear - 1.0) * polar_activity
}

fn rotate_center_about_spin_pole(center: DVec3, angle_rad: f64) -> Vec3 {
    let (sin_angle, cos_angle) = angle_rad.sin_cos();
    Vec3::new(
        (cos_angle * center.x - sin_angle * center.y) as f32,
        (sin_angle * center.x + cos_angle * center.y) as f32,
        center.z as f32,
    )
}

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    let amount = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storm_center_rotation_preserves_height_and_unit_length() {
        let center = DVec3::new(0.4, -0.7, 0.5).normalize();
        let rotated = rotate_center_about_spin_pole(center, 1.7);
        assert!((rotated.length() - 1.0).abs() < 1.0e-6);
        assert!((f64::from(rotated.z) - center.z).abs() < 1.0e-7);
    }

    #[test]
    fn ambient_lane_rate_preserves_retrograde_sign() {
        let appearance = SurfaceAppearance {
            band_count: 8.0,
            cloud_wind_shear: 0.0,
            jet_speed_multipliers: [-0.8; 10],
            ..test_appearance()
        };
        assert!((ambient_jet_rate_at_center(&appearance, 0.1) + 0.8).abs() < 1.0e-6);
    }

    #[test]
    fn relative_wind_preserves_lane_sign_and_strength_is_independent_of_w() {
        let mut appearance = test_appearance();
        appearance.features[0] = Vec4::new(1.0, 0.0, 0.0, 0.2);
        appearance.jet_speed_multipliers = [1.0; MAX_GAS_GIANT_BANDS];
        let mut wind = CloudWindSpeedMultiplier::default();
        let positive = evaluate_storm_motion(&appearance, 30_000.0, wind, 7.0e7);
        wind.cycle(30_000.0).unwrap();
        let cycled = evaluate_storm_motion(&appearance, 30_000.0, wind, 7.0e7);
        assert!(positive.winds[0].x > 0.0);
        assert_eq!(positive.winds[0].z, 1.0);
        assert_eq!(positive.winds[0].y, cycled.winds[0].y);

        appearance.jet_speed_multipliers = [-1.0; MAX_GAS_GIANT_BANDS];
        let retrograde = evaluate_storm_motion(
            &appearance,
            30_000.0,
            CloudWindSpeedMultiplier::default(),
            7.0e7,
        );
        assert!(retrograde.winds[0].x < 0.0);
        assert_eq!(retrograde.winds[0].z, -1.0);
    }

    #[test]
    fn adjacent_opposite_lanes_give_neighboring_storms_opposite_winds() {
        let mut appearance = test_appearance();
        appearance.storm_count = 2;
        appearance.band_count = 8.0;
        appearance.jet_speed_multipliers = [1.0; MAX_GAS_GIANT_BANDS];
        appearance.jet_speed_multipliers[5] = -1.0;
        let next_lane_z = (std::f32::consts::PI / 8.0).sin();
        appearance.features[0] = Vec4::new(1.0, 0.0, 0.0, 0.2);
        appearance.features[1] = Vec4::new(
            (1.0 - next_lane_z * next_lane_z).sqrt(),
            0.0,
            next_lane_z,
            0.2,
        );

        let motion = evaluate_storm_motion(
            &appearance,
            30_000.0,
            CloudWindSpeedMultiplier::default(),
            7.0e7,
        );

        assert!(motion.winds[0].x > 0.0);
        assert!(motion.winds[1].x < 0.0);
        assert_eq!(motion.winds[0].z, 1.0);
        assert_eq!(motion.winds[1].z, -1.0);
    }

    #[test]
    fn weak_relative_wind_reduces_exterior_deflection_smoothly() {
        let mut appearance = test_appearance();
        appearance.features[0] = Vec4::new(1.0, 0.0, 0.0, 0.2);
        appearance.jet_speed_multipliers = [0.1; MAX_GAS_GIANT_BANDS];

        let motion = evaluate_storm_motion(
            &appearance,
            30_000.0,
            CloudWindSpeedMultiplier::default(),
            7.0e7,
        );

        assert!((motion.winds[0].x - 7.5).abs() < 1.0e-5);
        assert!(motion.winds[0].y > 0.0);
        assert!(motion.winds[0].y < 0.05);
        assert_eq!(motion.winds[0].z, 1.0);
    }

    #[test]
    fn zero_relative_wind_disables_exterior_effects() {
        let mut appearance = test_appearance();
        appearance.features[0] = Vec4::new(1.0, 0.0, 0.0, 0.2);
        appearance.jet_speed_multipliers = [0.0; MAX_GAS_GIANT_BANDS];
        let motion = evaluate_storm_motion(
            &appearance,
            30_000.0,
            CloudWindSpeedMultiplier::default(),
            7.0e7,
        );

        assert_eq!(motion.winds[0], Vec4::ZERO);
    }

    #[test]
    fn edge_phase_and_center_are_independent_of_frame_history() {
        let appearance = test_appearance();
        let speed = CloudWindSpeedMultiplier::default();
        let first = evaluate_storm_motion(&appearance, 25_000.0, speed, 7.0e7);
        let same = evaluate_storm_motion(&appearance, 25_000.0, speed, 7.0e7);
        assert_eq!(first, same);
        assert!((first.phases[0].z - appearance.storm_edge_offsets[0].w).abs() > 0.01);
    }

    #[test]
    fn cycling_wind_multiplier_preserves_storm_pose_at_the_change_time() {
        let appearance = test_appearance();
        let elapsed_seconds = 25_000.0;
        let mut speed = CloudWindSpeedMultiplier::default();
        let before = evaluate_storm_motion(&appearance, elapsed_seconds, speed, 7.0e7);
        speed.cycle(elapsed_seconds).unwrap();
        let after = evaluate_storm_motion(&appearance, elapsed_seconds, speed, 7.0e7);

        assert!(
            before.centers[0]
                .truncate()
                .distance(after.centers[0].truncate())
                < 1.0e-6
        );
        assert!((before.phases[0].z - after.phases[0].z).abs() < 1.0e-6);
        assert!((before.phases[0].x - after.phases[0].x).abs() < 1.0e-6);
        assert!((before.phases[0].y - after.phases[0].y).abs() < 1.0e-6);
    }

    #[test]
    fn core_and_collar_use_distinct_signed_rates_and_seed_offsets() {
        let mut appearance = test_appearance();
        appearance.storm_material_seeds[0] = Vec4::new(0.3, 1.2, 0.0, 0.5);
        appearance.storm_flow_profiles[0].x = -2.0;
        let elapsed_seconds = 25_000.0;
        let wind = CloudWindSpeedMultiplier::default();
        let motion = evaluate_storm_motion(&appearance, elapsed_seconds, wind, 7.0e7);
        let angular_rate = f64::from(appearance.cloud_wind_speed_m_s) / 7.0e7;
        let core = wrapped_storm_material_phase(
            elapsed_seconds,
            angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
            wind,
            -0.9,
            appearance.cloud_fine_turnover_multiplier,
            0.3,
        );
        let collar = wrapped_storm_material_phase(
            elapsed_seconds,
            angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
            wind,
            -2.3,
            appearance.cloud_fine_turnover_multiplier,
            1.2,
        );

        assert!((f64::from(motion.phases[0].x) - core).abs() < 1.0e-6);
        assert!((f64::from(motion.phases[0].y) - collar).abs() < 1.0e-6);
        assert!((motion.phases[0].x - motion.phases[0].y).abs() > 0.1);
    }

    fn test_appearance() -> SurfaceAppearance {
        let mut appearance = SurfaceAppearance {
            storm_count: 1,
            cloud_wind_speed_m_s: 250.0,
            band_count: 8.0,
            storm_profiles: [Vec4::ONE; MAX_GAS_GIANT_STORMS],
            storm_flow_profiles: [Vec4::new(-2.0, 0.5, 0.0, 0.0); MAX_GAS_GIANT_STORMS],
            storm_edge_offsets: [Vec4::new(0.3, 1.1, 2.5, 0.7); MAX_GAS_GIANT_STORMS],
            storm_material_seeds: [Vec4::new(0.2, 0.8, 1.4, 0.5); MAX_GAS_GIANT_STORMS],
            jet_speed_multipliers: [1.0; 10],
            ..SurfaceAppearance::default()
        };
        appearance.features[0] = Vec4::new(0.8, 0.0, 0.6, 0.2);
        appearance
    }
}
