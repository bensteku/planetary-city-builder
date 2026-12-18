use super::super::{
    appearance::{
        RING_MOON_WAKE_PATCH_SLOTS, RING_MOON_WAKE_SHADER_SLOTS, RingMoonWakePatchUniform,
        RingMoonWakeUniform,
    },
    ring_wake_diagnostics::RingWakeDiagnostics,
    ring_wakes::candidate::evaluate_one_wake,
    ring_wakes::nodes::INCLINED_WAKE_TUNING,
    state::PresentationState,
};
use crate::universe::{BodyRecord, SandboxClock};
use bevy::math::DQuat;
use bevy::prelude::{Query, Vec3};
#[allow(clippy::too_many_arguments)]
pub(in crate::presentation) fn evaluate_ring_wakes(
    candidate_body_indices: &[usize],
    uniforms: &mut [RingMoonWakeUniform; RING_MOON_WAKE_SHADER_SLOTS],
    patch_uniforms: &mut [RingMoonWakePatchUniform; RING_MOON_WAKE_PATCH_SLOTS],
    diagnostics: &mut Vec<RingWakeDiagnostics>,
    host_index: usize,
    host: &BodyRecord,
    host_display_position: Vec3,
    host_display_radius: f32,
    ring_frame: DQuat,
    camera_ring_local: Vec3,
    camera_display_position: Vec3,
    camera_view_direction: Vec3,
    focal_pixels: f32,
    ring_visible: bool,
    clock: &SandboxClock,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> usize {
    uniforms.fill(RingMoonWakeUniform::default());
    patch_uniforms.fill(RingMoonWakePatchUniform::default());
    diagnostics.clear();
    let mut selected_weights = [f32::NEG_INFINITY; RING_MOON_WAKE_SHADER_SLOTS];
    let mut selected_diagnostic_indices = [usize::MAX; RING_MOON_WAKE_SHADER_SLOTS];
    let mut selected_count = 0;

    for &body_index in candidate_body_indices {
        let (wake_uniform, mut wake_diagnostics) = evaluate_one_wake(
            Some(body_index),
            host_index,
            host,
            host_display_position,
            host_display_radius,
            ring_frame,
            camera_ring_local,
            camera_display_position,
            camera_view_direction,
            focal_pixels,
            ring_visible,
            clock,
            presentation,
            body_records,
        );
        let diagnostics_index = diagnostics.len();
        if wake_diagnostics.eligible {
            let relevance_weight = wake_diagnostics
                .close_particle_weight
                .max(wake_diagnostics.node_patch_weight);
            let insertion_index = selected_weights[..selected_count]
                .iter()
                .position(|selected_weight| relevance_weight > *selected_weight)
                .unwrap_or(selected_count);

            if insertion_index < RING_MOON_WAKE_SHADER_SLOTS {
                if selected_count == RING_MOON_WAKE_SHADER_SLOTS {
                    let evicted_index = selected_diagnostic_indices[selected_count - 1];
                    diagnostics[evicted_index].reason = "eligible_but_outside_top_visible_wakes";
                    diagnostics[evicted_index].shader_slot_selected = false;
                    for node in &mut diagnostics[evicted_index].node_crossings {
                        node.patch_selected = false;
                    }
                } else {
                    selected_count += 1;
                }

                for slot in (insertion_index..selected_count - 1).rev() {
                    selected_weights[slot + 1] = selected_weights[slot];
                    selected_diagnostic_indices[slot + 1] = selected_diagnostic_indices[slot];
                    uniforms[slot + 1] = uniforms[slot];
                    patch_uniforms[(slot + 1) * 2] = patch_uniforms[slot * 2];
                    patch_uniforms[(slot + 1) * 2 + 1] = patch_uniforms[slot * 2 + 1];
                }
                selected_weights[insertion_index] = relevance_weight;
                selected_diagnostic_indices[insertion_index] = diagnostics_index;
                uniforms[insertion_index] = wake_uniform;
                patch_uniforms[insertion_index * 2] = wake_diagnostics.shader_node_patches[0];
                patch_uniforms[insertion_index * 2 + 1] = wake_diagnostics.shader_node_patches[1];
                wake_diagnostics.shader_slot_selected = true;
                for node in &mut wake_diagnostics.node_crossings {
                    node.patch_selected = node.patch_active;
                }
            } else {
                wake_diagnostics.reason = "eligible_but_outside_top_visible_wakes";
            }
        }
        diagnostics.push(wake_diagnostics);
    }
    let mut compacted_patches = [RingMoonWakePatchUniform::default(); RING_MOON_WAKE_PATCH_SLOTS];
    let mut compacted_count = 0;
    for patch in patch_uniforms.iter().take(selected_count * 2) {
        if patch.center_activity.z > INCLINED_WAKE_TUNING.minimum_patch_activity {
            compacted_patches[compacted_count] = *patch;
            compacted_count += 1;
        }
    }
    *patch_uniforms = compacted_patches;
    selected_count
}
