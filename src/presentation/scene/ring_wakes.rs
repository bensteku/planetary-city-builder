mod candidate;
mod collect;
mod encounters;
mod evaluate;
mod math;

pub(in crate::presentation) use collect::collect_wake_candidates;
pub(in crate::presentation) use encounters::RingPlaneContactSection;
pub(in crate::presentation) use evaluate::evaluate_ring_wakes;
pub(in crate::presentation) use math::PHYSICAL_SCALE_TOLERANCE;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) use math::{
    COPLANAR_ORBIT_TOLERANCE_RAD, RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION,
    SCALE_MEASUREMENT_ROUNDOFF,
};
