use crate::presentation::actions::{ActionQueue, GameAction};
use crate::universe::{BodyKind, MinorMoonOrbitClass};
use bevy::prelude::{Query, ResMut, info, warn};

pub(super) fn queue_ring_plane_moon_debug_sequence(
    mut actions: ResMut<ActionQueue>,
    bodies: Query<&crate::universe::BodyRecord>,
) {
    let focus_body = bodies.iter().find(|body| {
        body.kind == BodyKind::MinorMoon
            && body
                .minor_moon_properties
                .is_some_and(|properties| properties.orbit_class == MinorMoonOrbitClass::RingPlane)
    });
    let Some(body) = focus_body else {
        warn!("no generated ring-plane minor moon is available for the ring-wake debug startup");
        return;
    };

    let body_id = body.id;
    actions.push_local(GameAction::PauseTime);
    actions.push_local(GameAction::FocusBody { body_id });
    info!(focus = %body_id, "focused the first generated ring-plane minor moon for ring-wake inspection");
}
