use super::{DisplayScale, ScaleMode};

const FULL_PHYSICAL_BLEND_DISTANCE: f32 = 1.0e-4;
const MINOR_FOCUS_FULL_ADAPTIVE_DISTANCE: f32 = 32.0;
const STANDARD_SCALE_BLEND_RATE: f32 = 8.0;
const MINOR_FOCUS_SCALE_BLEND_RATE: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScaleModeTransition {
    from_weights: [f32; 3],
    from_adaptive_blend: f32,
    elapsed_seconds: f32,
}

impl ScaleModeTransition {
    fn new(from_weights: [f32; 3], from_adaptive_blend: f32) -> Self {
        Self {
            from_weights,
            from_adaptive_blend,
            elapsed_seconds: 0.0,
        }
    }

    pub(super) fn progress(self) -> f32 {
        (self.elapsed_seconds / DisplayScale::MODE_TRANSITION_DURATION_SECONDS).clamp(0.0, 1.0)
    }
}

impl DisplayScale {
    /// Smoothly interpolate between scale profiles over one second of presentation time.
    pub const MODE_TRANSITION_DURATION_SECONDS: f32 = 1.0;

    pub fn cycle_mode(&mut self) -> ScaleMode {
        let next_mode = match self.preferred_mode {
            ScaleMode::Adaptive => ScaleMode::Presentation,
            ScaleMode::Presentation => ScaleMode::Physical,
            ScaleMode::Physical => ScaleMode::Adaptive,
        };
        self.request_mode(next_mode);
        next_mode
    }

    #[cfg(test)]
    pub(crate) fn set_mode(&mut self, mode: ScaleMode) {
        self.preferred_mode = mode;
        if self.adaptive_forced {
            return;
        }
        self.mode = mode;
        self.mode_weights = one_hot_mode_weights(mode);
        self.mode_transition = None;
    }

    pub(crate) fn request_mode(&mut self, mode: ScaleMode) {
        self.preferred_mode = mode;
        if !self.adaptive_forced {
            self.begin_mode_transition(mode);
        }
    }

    pub(crate) fn force_adaptive(&mut self) {
        self.adaptive_forced = true;
        if self.mode != ScaleMode::Adaptive {
            self.begin_mode_transition(ScaleMode::Adaptive);
        } else if self.mode_transition.is_none() && self.adaptive_blend > 1.0e-5 {
            self.mode_transition = Some(ScaleModeTransition::new(
                self.mode_weights,
                self.adaptive_blend,
            ));
        }
    }

    pub(crate) fn restore_preferred_mode(&mut self) {
        self.adaptive_forced = false;
        self.begin_mode_transition(self.preferred_mode);
    }

    fn begin_mode_transition(&mut self, mode: ScaleMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.mode_transition = Some(ScaleModeTransition::new(
            self.mode_weights,
            self.adaptive_blend,
        ));
    }

    /// Smooth the selected profile and adaptive physical zoom over presentation time.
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
        let adaptive_target = match minor_focus_zoom_range {
            Some((start_distance, minimum_distance)) => {
                Self::minor_focus_adaptive_blend(camera_distance, start_distance, minimum_distance)
            }
            None => Self::adaptive_blend(camera_distance),
        };

        if let Some(mut transition) = self.mode_transition {
            transition.elapsed_seconds = (transition.elapsed_seconds + delta_seconds.max(0.0))
                .min(Self::MODE_TRANSITION_DURATION_SECONDS);
            let amount = smoothstep(transition.progress());
            let target_adaptive_blend = if self.adaptive_forced {
                0.0
            } else {
                adaptive_target
            };
            if self.mode == ScaleMode::Adaptive {
                self.adaptive_blend = transition.from_adaptive_blend
                    + (target_adaptive_blend - transition.from_adaptive_blend) * amount;
            }
            let target_weights = one_hot_mode_weights(self.mode);
            self.mode_weights = std::array::from_fn(|index| {
                transition.from_weights[index]
                    + (target_weights[index] - transition.from_weights[index]) * amount
            });
            if transition.progress() >= 1.0 {
                self.mode_weights = target_weights;
                if self.mode == ScaleMode::Adaptive {
                    self.adaptive_blend = target_adaptive_blend;
                }
                self.mode_transition = None;
            } else {
                self.mode_transition = Some(transition);
            }
            return;
        }

        match self.mode {
            ScaleMode::Adaptive => {
                let adaptive_target = if self.adaptive_forced {
                    0.0
                } else {
                    adaptive_target
                };
                let blend_rate = if minor_zoom_active {
                    MINOR_FOCUS_SCALE_BLEND_RATE
                } else {
                    STANDARD_SCALE_BLEND_RATE
                };
                let amount = 1.0 - (-blend_rate * delta_seconds.max(0.0)).exp();
                self.adaptive_blend += (adaptive_target - self.adaptive_blend) * amount;
                if (adaptive_target - self.adaptive_blend).abs() < 1.0e-5 {
                    self.adaptive_blend = adaptive_target;
                }
                self.mode_weights = [1.0, 0.0, 0.0];
            }
            ScaleMode::Presentation => self.mode_weights = [0.0, 1.0, 0.0],
            ScaleMode::Physical => self.mode_weights = [0.0, 0.0, 1.0],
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
}

fn one_hot_mode_weights(mode: ScaleMode) -> [f32; 3] {
    match mode {
        ScaleMode::Adaptive => [1.0, 0.0, 0.0],
        ScaleMode::Presentation => [0.0, 1.0, 0.0],
        ScaleMode::Physical => [0.0, 0.0, 1.0],
    }
}

fn smoothstep(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}
