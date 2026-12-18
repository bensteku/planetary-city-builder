mod candidate;
mod collect;
mod evaluate;
mod math;
pub(in crate::presentation) mod nodes;

pub(in crate::presentation) use collect::collect_wake_candidates;
pub(in crate::presentation) use evaluate::evaluate_ring_wakes;
pub(in crate::presentation) use math::PHYSICAL_SCALE_TOLERANCE;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use math::{
    RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION, SCALE_MEASUREMENT_ROUNDOFF,
};
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use nodes::{
    INCLINATION_FADE_SINE, INCLINED_WAKE_TUNING, MAXIMUM_DECAY_ORBITS,
};
