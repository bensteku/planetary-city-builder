use super::{
    cloud_wind::CloudWindSpeedMultiplier,
    gas_giant::{MAX_GAS_GIANT_BANDS, MAX_GAS_GIANT_STORMS},
    surface::SurfaceAppearance,
};
use bevy::math::DVec3;
use bevy::prelude::{Vec3, Vec4};

const STORM_DRIFT_RATE_FRACTION: f64 = 0.70;
const STORM_EDGE_RATE_FRACTION: f64 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct StormMotionUniforms {
    pub(in crate::presentation) centers: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(in crate::presentation) phases: [Vec4; MAX_GAS_GIANT_STORMS],
}

impl Default for StormMotionUniforms {
    fn default() -> Self {
        Self {
            centers: [Vec4::ZERO; MAX_GAS_GIANT_STORMS],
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
        let drift_phase =
            wind_multiplier.wrapped_bulk_phase(elapsed_seconds, wind_angular_rate, drift_rate, 0.0);
        let moving_center = rotate_center_about_spin_pole(center, drift_phase);

        let circulation_harmonic = f64::from(appearance.storm_flow_profiles[storm_index].x);
        let edge_phase = wind_multiplier.wrapped_bulk_phase(
            elapsed_seconds,
            wind_angular_rate,
            STORM_EDGE_RATE_FRACTION * circulation_harmonic.abs(),
            f64::from(appearance.storm_edge_offsets[storm_index].w),
        );

        motion.centers[storm_index] = moving_center.extend(drift_rate as f32);
        motion.phases[storm_index] = Vec4::new(0.0, 0.0, edge_phase as f32, 0.0);
    }

    motion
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
    }

    fn test_appearance() -> SurfaceAppearance {
        let mut appearance = SurfaceAppearance {
            storm_count: 1,
            cloud_wind_speed_m_s: 250.0,
            band_count: 8.0,
            storm_profiles: [Vec4::ONE; MAX_GAS_GIANT_STORMS],
            storm_flow_profiles: [Vec4::new(-2.0, 0.5, 0.0, 0.0); MAX_GAS_GIANT_STORMS],
            storm_edge_offsets: [Vec4::new(0.3, 1.1, 2.5, 0.7); MAX_GAS_GIANT_STORMS],
            jet_speed_multipliers: [1.0; 10],
            ..SurfaceAppearance::default()
        };
        appearance.features[0] = Vec4::new(0.8, 0.0, 0.6, 0.2);
        appearance
    }
}
