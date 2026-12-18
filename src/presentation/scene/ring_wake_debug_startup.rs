use crate::presentation::actions::{ActionQueue, GameAction};
use crate::universe::{BodyId, SystemId};
use bevy::prelude::{ResMut, info};

const DEBUG_FOCUS_BODY: BodyId = BodyId::minor_moon(SystemId(1), 0, 8);
const DEBUG_CROSSING_APPROACH_TIME_SECONDS: f64 = 9_874.736;

pub(super) fn queue_inclined_ring_wake_debug_sequence(mut actions: ResMut<ActionQueue>) {
    for action in [
        GameAction::PauseTime,
        GameAction::SetSimulationTime {
            elapsed_seconds: DEBUG_CROSSING_APPROACH_TIME_SECONDS,
        },
        GameAction::FocusBody {
            body_id: DEBUG_FOCUS_BODY,
        },
    ] {
        actions.push_local(action);
    }

    info!(
        focus = %DEBUG_FOCUS_BODY,
        sandbox_time_seconds = DEBUG_CROSSING_APPROACH_TIME_SECONDS,
        "queued inclined ring-wake debug startup just before a ring-plane crossing"
    );
}
