use super::{
    cloud_wind::{CloudWindSpeedMultiplier, GAS_FINE_CLOUD_ADVECTION_FACTOR},
    gas_giant::MAX_GAS_GIANT_BANDS,
    surface::SurfaceAppearance,
};
use bevy::prelude::Vec4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::presentation) struct JetPhaseUniforms {
    pub(in crate::presentation) profiles: [Vec4; MAX_GAS_GIANT_BANDS],
    pub(in crate::presentation) cap_bulk_phase: f32,
    pub(in crate::presentation) cap_fine_phase: f32,
}

impl Default for JetPhaseUniforms {
    fn default() -> Self {
        Self {
            profiles: [Vec4::ZERO; MAX_GAS_GIANT_BANDS],
            cap_bulk_phase: 0.0,
            cap_fine_phase: 0.0,
        }
    }
}

pub(in crate::presentation) fn evaluate_jet_phases(
    appearance: &SurfaceAppearance,
    elapsed_seconds: f64,
    wind_multiplier: CloudWindSpeedMultiplier,
    body_radius_m: f64,
) -> JetPhaseUniforms {
    let mut phases = JetPhaseUniforms::default();
    let band_frequency = f64::from(appearance.band_count);
    if !elapsed_seconds.is_finite()
        || !band_frequency.is_finite()
        || band_frequency <= 0.0
        || !body_radius_m.is_finite()
        || body_radius_m <= 0.0
        || !appearance.cloud_wind_speed_m_s.is_finite()
        || !appearance.cloud_wind_shear.is_finite()
        || !appearance.cloud_fine_turnover_multiplier.is_finite()
        || appearance.cloud_fine_turnover_multiplier <= 0.0
    {
        return phases;
    }

    let wind_angular_rate = f64::from(appearance.cloud_wind_speed_m_s) / body_radius_m;
    if !wind_angular_rate.is_finite() {
        return phases;
    }

    for (lane_index, profile) in phases.profiles.iter_mut().enumerate() {
        let latitude = ((lane_index as f64 - 4.0) * std::f64::consts::PI / band_frequency)
            .clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
        let shear = f64::from(appearance.cloud_wind_shear)
            * (latitude * band_frequency + std::f64::consts::FRAC_PI_2).sin();
        let signed_rate = f64::from(appearance.jet_speed_multipliers[lane_index]) + shear;
        if !signed_rate.is_finite() {
            continue;
        }
        let bulk_phase = wind_multiplier.wrapped_bulk_phase(
            elapsed_seconds,
            wind_angular_rate,
            signed_rate,
            0.0,
        );
        let fine_phase = wind_multiplier.wrapped_fine_relative_phase(
            elapsed_seconds,
            wind_angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
            signed_rate,
            appearance.cloud_fine_turnover_multiplier,
        );
        *profile = Vec4::new(
            signed_rate as f32,
            bulk_phase as f32,
            fine_phase as f32,
            0.0,
        );
    }

    phases.cap_bulk_phase =
        wind_multiplier.wrapped_bulk_phase(elapsed_seconds, wind_angular_rate, 1.0, 0.0) as f32;
    phases.cap_fine_phase = wind_multiplier.wrapped_fine_relative_phase(
        elapsed_seconds,
        wind_angular_rate * GAS_FINE_CLOUD_ADVECTION_FACTOR,
        1.0,
        appearance.cloud_fine_turnover_multiplier,
    ) as f32;
    phases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jet_phase_profiles_use_signed_lane_rates_and_nominal_latitude_shear() {
        let mut appearance = test_appearance();
        appearance.cloud_wind_shear = 0.37;
        appearance.cloud_fine_turnover_multiplier = 1.24;
        appearance.jet_speed_multipliers = [-1.4, -0.8, -0.2, 0.3, 0.7, 1.0, 1.2, 0.8, 0.4, -0.5];
        let elapsed_seconds = 58_321.0;
        let body_radius_m = 7.0e7;
        let wind = CloudWindSpeedMultiplier::default();
        let motion = evaluate_jet_phases(&appearance, elapsed_seconds, wind, body_radius_m);

        for lane in 0..MAX_GAS_GIANT_BANDS {
            let latitude = ((lane as f64 - 4.0) * std::f64::consts::PI
                / f64::from(appearance.band_count))
            .clamp(-std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
            let shear = f64::from(appearance.cloud_wind_shear)
                * (latitude * f64::from(appearance.band_count) + std::f64::consts::FRAC_PI_2).sin();
            let expected_rate = f64::from(appearance.jet_speed_multipliers[lane]) + shear;
            assert!((f64::from(motion.profiles[lane].x) - expected_rate).abs() < 1.0e-6);
            assert!((0.0..std::f32::consts::TAU).contains(&motion.profiles[lane].y));
            assert!((0.0..std::f32::consts::TAU).contains(&motion.profiles[lane].z));
        }
        assert!(motion.profiles[0].x < 0.0);
        assert!((0.0..std::f32::consts::TAU).contains(&motion.cap_bulk_phase));
        assert!((0.0..std::f32::consts::TAU).contains(&motion.cap_fine_phase));
    }

    #[test]
    fn cycling_w_preserves_every_jet_phase_at_the_change_time() {
        let mut appearance = test_appearance();
        appearance.cloud_wind_shear = 0.29;
        appearance.cloud_fine_turnover_multiplier = 0.93;
        appearance.jet_speed_multipliers = [-1.2, -0.6, -0.1, 0.2, 0.9, 1.4, 0.8, 0.4, 1.1, -0.3];
        let elapsed_seconds = 123_456.0;
        let mut wind = CloudWindSpeedMultiplier::default();
        let before = evaluate_jet_phases(&appearance, elapsed_seconds, wind, 8.0e7);
        wind.cycle(elapsed_seconds).unwrap();
        let after = evaluate_jet_phases(&appearance, elapsed_seconds, wind, 8.0e7);

        for (before, after) in before.profiles.iter().zip(after.profiles) {
            assert_eq!(before.x, after.x);
            assert!((before.y - after.y).abs() < 1.0e-5);
            assert!((before.z - after.z).abs() < 1.0e-5);
        }
        assert!((before.cap_bulk_phase - after.cap_bulk_phase).abs() < 1.0e-5);
        assert!((before.cap_fine_phase - after.cap_fine_phase).abs() < 1.0e-5);
    }

    fn test_appearance() -> SurfaceAppearance {
        SurfaceAppearance {
            cloud_wind_speed_m_s: 250.0,
            cloud_fine_turnover_multiplier: 1.0,
            band_count: 8.0,
            jet_speed_multipliers: [1.0; MAX_GAS_GIANT_BANDS],
            ..SurfaceAppearance::default()
        }
    }
}
