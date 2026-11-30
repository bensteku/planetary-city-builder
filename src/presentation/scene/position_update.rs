use super::{
    body_positions::update_body_positions, frame_positions::update_frame_positions,
    state::PresentationState,
};
use crate::presentation::{DisplayScale, navigation::NavigationState};
use crate::universe::{BodyRecord, OrbitalFrameRecord, SandboxClock};
use bevy::prelude::*;

pub(super) fn update_scene_positions(
    clock: Res<SandboxClock>,
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    frame_records: Query<&OrbitalFrameRecord>,
) {
    presentation.display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.frame_display_positions.clear();
    presentation.frame_physical_positions_m.clear();
    presentation.frame_orbit_bounds.clear();
    presentation.system_pan_radius = 0.0;

    update_frame_positions(&clock, &display_scale, &mut presentation, &frame_records);
    update_body_positions(
        &clock,
        &display_scale,
        &navigation,
        &mut presentation,
        &body_records,
        &frame_records,
    );
}
