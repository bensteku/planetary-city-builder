use bevy::prelude::Resource;
use std::f64::consts::TAU;

pub(in crate::presentation) const GAS_FINE_CLOUD_TURNOVER_RATE: f64 = 1_000.0;
pub(in crate::presentation) const GAS_FINE_CLOUD_ADVECTION_FACTOR: f64 = 3.0;
pub(in crate::presentation) const GAS_TEMPORAL_FILTER_STRENGTH: f32 = 1.5;
const CLOUD_WIND_SPEED_MULTIPLIERS: [f64; 16] = [
    1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0, 10.0, 20.0, 50.0, 100.0, 250.0, 500.0, 1_000.0,
];

#[derive(Resource, Clone, Copy)]
pub(in crate::presentation) struct CloudWindSpeedMultiplier {
    index: usize,
    phase_offset_seconds: f64,
    fine_phase_offset_seconds: f64,
}

impl Default for CloudWindSpeedMultiplier {
    fn default() -> Self {
        Self {
            index: 0,
            phase_offset_seconds: 0.0,
            fine_phase_offset_seconds: 0.0,
        }
    }
}

impl CloudWindSpeedMultiplier {
    pub(in crate::presentation) fn multiplier(self) -> f64 {
        CLOUD_WIND_SPEED_MULTIPLIERS[self.index]
    }

    pub(in crate::presentation) fn wrapped_bulk_phase(
        self,
        elapsed_seconds: f64,
        angular_rate: f64,
        rate_multiplier: f64,
        phase_offset_rad: f64,
    ) -> f64 {
        let base_rate = angular_rate * rate_multiplier;
        let offset_phase = wrapped_phase(self.phase_offset_seconds, base_rate, phase_offset_rad);
        wrapped_phase(elapsed_seconds, base_rate * self.multiplier(), offset_phase)
    }

    pub(in crate::presentation) fn wrapped_fine_relative_phase(
        self,
        elapsed_seconds: f64,
        angular_rate: f64,
        rate_multiplier: f64,
        fine_turnover_multiplier: f32,
    ) -> f64 {
        if !fine_turnover_multiplier.is_finite() || fine_turnover_multiplier <= 0.0 {
            return 0.0;
        }

        let multiplier = self.multiplier();
        let relative_rate_multiplier =
            GAS_FINE_CLOUD_TURNOVER_RATE * multiplier * f64::from(fine_turnover_multiplier)
                - multiplier;
        let relative_offset_seconds = self.fine_phase_offset_seconds
            * f64::from(fine_turnover_multiplier)
            - self.phase_offset_seconds;
        let signed_angular_rate = angular_rate * rate_multiplier;
        wrapped_phase(
            elapsed_seconds,
            signed_angular_rate * relative_rate_multiplier,
            signed_angular_rate * relative_offset_seconds,
        )
    }

    pub(in crate::presentation) fn cycle(&mut self, elapsed_seconds: f64) -> Result<f64, String> {
        let previous_multiplier = self.multiplier();
        let next_index = (self.index + 1) % CLOUD_WIND_SPEED_MULTIPLIERS.len();
        let next_multiplier = CLOUD_WIND_SPEED_MULTIPLIERS[next_index];
        let next_phase_offset =
            self.phase_offset_seconds + elapsed_seconds * (previous_multiplier - next_multiplier);
        let previous_fine_multiplier = previous_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let next_fine_multiplier = next_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let next_fine_phase_offset = self.fine_phase_offset_seconds
            + elapsed_seconds * (previous_fine_multiplier - next_fine_multiplier);
        if !next_phase_offset.is_finite() || !next_fine_phase_offset.is_finite() {
            return Err("cloud wind phase offset overflowed".to_owned());
        }

        self.index = next_index;
        self.phase_offset_seconds = next_phase_offset;
        self.fine_phase_offset_seconds = next_fine_phase_offset;
        Ok(next_multiplier)
    }
}

pub(in crate::presentation) fn wrapped_phase(
    elapsed_seconds: f64,
    angular_rate: f64,
    offset_rad: f64,
) -> f64 {
    if !elapsed_seconds.is_finite() || !angular_rate.is_finite() || !offset_rad.is_finite() {
        return 0.0;
    }

    let offset_rad = offset_rad.rem_euclid(TAU);
    if angular_rate == 0.0 {
        return offset_rad;
    }

    let period_seconds = TAU / angular_rate.abs();
    if !(period_seconds.is_finite() && period_seconds > 0.0) {
        let phase = elapsed_seconds * angular_rate + offset_rad;
        return if phase.is_finite() {
            phase.rem_euclid(TAU)
        } else {
            0.0
        };
    }

    (elapsed_seconds.rem_euclid(period_seconds) * angular_rate + offset_rad).rem_euclid(TAU)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase_distance(a: f64, b: f64) -> f64 {
        let difference = (a - b + std::f64::consts::PI).rem_euclid(TAU) - std::f64::consts::PI;
        difference.abs()
    }

    #[test]
    fn wrapped_phase_handles_signed_rates_and_zero_rate() {
        let positive = wrapped_phase(1.0, 1.0, 0.0);
        let negative = wrapped_phase(1.0, -1.0, 0.0);
        assert!((positive - 1.0).abs() < 1.0e-12);
        assert!(phase_distance(negative, TAU - 1.0) < 1.0e-12);
        assert!((wrapped_phase(10.0, 0.0, -0.5) - (TAU - 0.5)).abs() < 1.0e-12);
    }

    #[test]
    fn wrapped_phase_is_continuous_across_positive_and_negative_periods() {
        for rate in [0.7_f64, -1.3] {
            let period = TAU / rate.abs();
            let offset = 1.27;
            let before = wrapped_phase(period - 1.0e-8, rate, offset);
            let after = wrapped_phase(period + 1.0e-8, rate, offset);
            assert!(phase_distance(before, after) < 3.0e-8);
        }
    }

    #[test]
    fn wrapped_phase_remains_finite_for_large_elapsed_times() {
        let phase = wrapped_phase(1.0e300, -1.0e-200, 2.0);
        assert!(phase.is_finite());
        assert!((0.0..TAU).contains(&phase));
        assert_eq!(wrapped_phase(f64::INFINITY, 1.0, 0.0), 0.0);
    }

    #[test]
    fn cycling_wind_multiplier_preserves_bulk_phase_at_the_change_time() {
        let mut multiplier = CloudWindSpeedMultiplier::default();
        let elapsed_seconds = 12_345.0;
        let angular_rate = 2.1e-4;
        let rate_multiplier = -0.83;
        let offset = 0.37;
        let before =
            multiplier.wrapped_bulk_phase(elapsed_seconds, angular_rate, rate_multiplier, offset);
        multiplier.cycle(elapsed_seconds).unwrap();
        let after =
            multiplier.wrapped_bulk_phase(elapsed_seconds, angular_rate, rate_multiplier, offset);
        assert!(phase_distance(before, after) < 1.0e-12);
    }

    #[test]
    fn wrapped_fine_relative_phase_preserves_phase_when_w_changes() {
        let mut multiplier = CloudWindSpeedMultiplier::default();
        let elapsed_seconds = 43_210.0;
        let angular_rate = 2.1e-4 * GAS_FINE_CLOUD_ADVECTION_FACTOR;
        let lane_rate = -1.37;
        let turnover = 1.29;
        let before = multiplier.wrapped_fine_relative_phase(
            elapsed_seconds,
            angular_rate,
            lane_rate,
            turnover,
        );
        multiplier.cycle(elapsed_seconds).unwrap();
        let after = multiplier.wrapped_fine_relative_phase(
            elapsed_seconds,
            angular_rate,
            lane_rate,
            turnover,
        );
        assert!(phase_distance(before, after) < 1.0e-10);
    }

    #[test]
    fn wrapped_fine_relative_phase_is_seek_deterministic_for_signed_rates() {
        let mut multiplier = CloudWindSpeedMultiplier::default();
        multiplier.cycle(7_500.0).unwrap();
        multiplier.cycle(19_000.0).unwrap();
        for lane_rate in [-1.4, 0.0, 1.7] {
            let first = multiplier.wrapped_fine_relative_phase(80_000.0, 4.0e-5, lane_rate, 1.18);
            let forward =
                multiplier.wrapped_fine_relative_phase(120_000.0, 4.0e-5, lane_rate, 1.18);
            let seeked = multiplier.wrapped_fine_relative_phase(80_000.0, 4.0e-5, lane_rate, 1.18);
            assert_eq!(first, seeked);
            assert!((0.0..TAU).contains(&forward));
            assert!((0.0..TAU).contains(&first));
        }
    }
}
