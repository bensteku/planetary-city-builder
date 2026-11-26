use std::fmt;

use bevy::prelude::Resource;

/// One simulation day advances for each real second by default in the M1.2 sandbox.
pub const DEFAULT_SANDBOX_TIME_SCALE: f64 = 86_400.0;

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SandboxClock {
    elapsed_seconds: f64,
    time_scale: f64,
    paused: bool,
}

impl Default for SandboxClock {
    fn default() -> Self {
        Self {
            elapsed_seconds: 0.0,
            time_scale: DEFAULT_SANDBOX_TIME_SCALE,
            paused: false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SandboxClockError {
    InvalidRealDelta,
    InvalidTimeScale,
    InvalidElapsedTime,
    ElapsedTimeOverflow,
}

impl fmt::Display for SandboxClockError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRealDelta => {
                write!(formatter, "real-time delta must be finite and nonnegative")
            }
            Self::InvalidTimeScale => write!(
                formatter,
                "sandbox time scale must be finite and nonnegative"
            ),
            Self::InvalidElapsedTime => {
                write!(
                    formatter,
                    "sandbox elapsed time must be finite and nonnegative"
                )
            }
            Self::ElapsedTimeOverflow => write!(formatter, "sandbox elapsed time overflowed"),
        }
    }
}

impl std::error::Error for SandboxClockError {}

impl SandboxClock {
    pub fn elapsed_seconds(self) -> f64 {
        self.elapsed_seconds
    }

    pub fn time_scale(self) -> f64 {
        self.time_scale
    }

    pub fn is_paused(self) -> bool {
        self.paused
    }

    pub fn set_time_scale(&mut self, time_scale: f64) -> Result<(), SandboxClockError> {
        if !time_scale.is_finite() || time_scale < 0.0 {
            return Err(SandboxClockError::InvalidTimeScale);
        }
        self.time_scale = time_scale;
        Ok(())
    }

    pub fn set_elapsed_seconds(&mut self, elapsed_seconds: f64) -> Result<(), SandboxClockError> {
        if !elapsed_seconds.is_finite() || elapsed_seconds < 0.0 {
            return Err(SandboxClockError::InvalidElapsedTime);
        }
        self.elapsed_seconds = elapsed_seconds;
        Ok(())
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Advance the sandbox from an elapsed frame duration; orbital state is evaluated separately.
    pub fn advance(&mut self, real_delta_seconds: f64) -> Result<(), SandboxClockError> {
        if !real_delta_seconds.is_finite() || real_delta_seconds < 0.0 {
            return Err(SandboxClockError::InvalidRealDelta);
        }
        if self.paused || self.time_scale == 0.0 {
            return Ok(());
        }

        let elapsed_seconds = self.elapsed_seconds + real_delta_seconds * self.time_scale;
        if !elapsed_seconds.is_finite() {
            return Err(SandboxClockError::ElapsedTimeOverflow);
        }
        self.elapsed_seconds = elapsed_seconds;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_scales_elapsed_time_and_pause_stops_it() {
        let mut clock = SandboxClock::default();
        clock.advance(2.0).unwrap();
        assert_eq!(clock.elapsed_seconds(), 2.0 * DEFAULT_SANDBOX_TIME_SCALE);

        clock.set_paused(true);
        clock.advance(10.0).unwrap();
        assert_eq!(clock.elapsed_seconds(), 2.0 * DEFAULT_SANDBOX_TIME_SCALE);
    }

    #[test]
    fn clock_rejects_invalid_deltas_and_scales() {
        let mut clock = SandboxClock::default();
        assert_eq!(
            clock.advance(f64::NAN),
            Err(SandboxClockError::InvalidRealDelta)
        );
        assert_eq!(
            clock.set_time_scale(f64::INFINITY),
            Err(SandboxClockError::InvalidTimeScale)
        );
    }
}
