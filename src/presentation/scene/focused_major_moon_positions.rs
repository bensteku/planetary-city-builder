use super::ring_aware_orbits::scale_orbital_offset;
use super::state::PresentationState;
use crate::presentation::ScaleMode;
use crate::universe::{BodyId, BodyKind, OrbitalPosition};

pub(super) fn apply_focused_major_moon_positions(
    focused_body_id: Option<BodyId>,
    scale_mode: ScaleMode,
    presentation: &mut PresentationState,
) {
    if scale_mode == ScaleMode::Presentation {
        return;
    }
    let Some(focused_body_id) = focused_body_id else {
        return;
    };
    let Some(focused_major_moon_index) = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == focused_body_id)
    else {
        return;
    };
    let (focused_kind, host_index, scale) = {
        let focused_major_moon = &presentation.bodies[focused_major_moon_index];
        (
            focused_major_moon.kind,
            focused_major_moon.parent_index,
            focused_major_moon.presentation_orbit_scale_factor,
        )
    };
    if !matches!(focused_kind, BodyKind::RockyMoon | BodyKind::IcyMoon) {
        return;
    }
    let Some(host_index) = host_index else {
        return;
    };
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let host_system_display_position = presentation.system_display_positions[host_index];
    let host_physical_position = presentation.physical_positions_m[host_index];
    for (index, body_link) in presentation.bodies.iter().enumerate() {
        if body_link.kind != BodyKind::MinorMoon || body_link.parent_index != Some(host_index) {
            continue;
        }
        let Some(physical_position) = presentation.physical_positions_m.get(index).copied() else {
            continue;
        };
        let physical_offset = physical_position - host_physical_position;
        let physical_offset = OrbitalPosition {
            x_m: physical_offset.x,
            y_m: physical_offset.y,
            z_m: physical_offset.z,
        };
        let system_display_position =
            host_system_display_position + scale_orbital_offset(physical_offset, scale).as_dvec3();
        presentation.system_display_positions[index] = system_display_position;
    }
}
