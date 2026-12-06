use super::{
    adaptive_layout::adaptive_focus_context_spacing_target, body_positions::update_body_positions,
    frame_positions::update_frame_positions, state::PresentationState,
};
use crate::presentation::{DisplayScale, ScaleMode, navigation::NavigationState};
use crate::universe::{BodyRecord, OrbitalFrameRecord, SandboxClock};
use bevy::prelude::*;

pub(super) fn update_scene_positions(
    time: Res<Time<Real>>,
    clock: Res<SandboxClock>,
    mut display_scale: ResMut<DisplayScale>,
    navigation: Res<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    frame_records: Query<&OrbitalFrameRecord>,
) {
    let target_spacing_scale = if display_scale.mode() == ScaleMode::Adaptive {
        adaptive_focus_context_spacing_target(
            &display_scale,
            &navigation,
            &presentation,
            &body_records,
        )
    } else {
        1.0
    };
    display_scale.advance_adaptive_context_spacing_scale(time.delta_secs(), target_spacing_scale);
    let context_spacing_scale = display_scale.adaptive_context_spacing_scale();

    presentation.display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.frame_display_positions.clear();
    presentation.frame_physical_positions_m.clear();
    presentation.frame_orbit_bounds.clear();
    presentation.system_pan_radius = 0.0;

    update_frame_positions(
        &clock,
        &display_scale,
        context_spacing_scale,
        &mut presentation,
        &frame_records,
    );
    update_body_positions(
        &clock,
        &display_scale,
        context_spacing_scale,
        &navigation,
        &mut presentation,
        &body_records,
        &frame_records,
    );
}
