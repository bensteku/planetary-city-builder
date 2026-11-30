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

    pub(in crate::presentation) fn effective_elapsed_seconds(self, elapsed_seconds: f64) -> f64 {
        elapsed_seconds * self.multiplier() + self.phase_offset_seconds
    }

    pub(in crate::presentation) fn fine_relative_advection_phase(
        self,
        elapsed_seconds: f64,
        wind_speed_m_s: f32,
        radius_m: f64,
        fine_turnover_multiplier: f32,
    ) -> f32 {
        if !elapsed_seconds.is_finite()
            || !wind_speed_m_s.is_finite()
            || wind_speed_m_s <= 0.0
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !fine_turnover_multiplier.is_finite()
            || fine_turnover_multiplier <= 0.0
        {
            return 0.0;
        }

        let coarse_multiplier = self.multiplier();
        // W scales both the resolved wind and the fine cloud turnover. The fine
        // phase is made relative to the coarse phase below, so their shared
        // motion is not counted twice in the shader.
        let fine_multiplier = coarse_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let relative_elapsed = elapsed_seconds
            * (fine_multiplier * f64::from(fine_turnover_multiplier) - coarse_multiplier)
            + self.fine_phase_offset_seconds * f64::from(fine_turnover_multiplier)
            - self.phase_offset_seconds;
        let angular_rate = f64::from(wind_speed_m_s) / radius_m * GAS_FINE_CLOUD_ADVECTION_FACTOR;
        let phase = relative_elapsed * angular_rate;
        if !phase.is_finite() || !angular_rate.is_finite() || angular_rate <= 0.0 {
            return 0.0;
        }
        phase.rem_euclid(TAU) as f32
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
pub(in crate::presentation) fn cloud_wind_phase(
    elapsed_seconds: f64,
    wind_speed_m_s: f32,
    radius_m: f64,
) -> f32 {
    if !elapsed_seconds.is_finite()
        || !wind_speed_m_s.is_finite()
        || wind_speed_m_s <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return 0.0;
    }

    let angular_rate = f64::from(wind_speed_m_s) / radius_m;
    let period_seconds = TAU / angular_rate;
    if !period_seconds.is_finite() || period_seconds <= 0.0 {
        return 0.0;
    }
    (elapsed_seconds.rem_euclid(period_seconds) * angular_rate).rem_euclid(TAU) as f32
}
