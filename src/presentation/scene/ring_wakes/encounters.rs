use super::super::ring_wake_diagnostics::RingWakeDiagnostics;
use crate::universe::OrbitElements;
use bevy::math::DQuat;
mod contact;
mod geometry;

pub(in crate::presentation) use contact::RingPlaneContactSection;
pub(super) use contact::evaluate_ring_plane_contact_section;
pub(super) use geometry::evaluate_ring_plane_nodes;
#[cfg(test)]
pub(super) use geometry::orbit_plane_normal;

#[allow(clippy::too_many_arguments)]
pub(super) fn record_ring_plane_nodes(
    orbit: OrbitElements,
    total_mass_kg: f64,
    host_mass_kg: f64,
    ring_frame: DQuat,
    elapsed_seconds: f64,
    inner_radius_m: f64,
    outer_radius_m: f64,
    host_radius_m: f64,
    plane_alignment_dot: f64,
    diagnostics: &mut RingWakeDiagnostics,
) -> bool {
    let Some(nodes) = evaluate_ring_plane_nodes(
        orbit,
        total_mass_kg,
        host_mass_kg,
        ring_frame,
        elapsed_seconds,
    ) else {
        return false;
    };
    let ascending_in_band = (inner_radius_m..=outer_radius_m).contains(&nodes.ascending.radius_m);
    let descending_in_band = (inner_radius_m..=outer_radius_m).contains(&nodes.descending.radius_m);
    diagnostics.inclination_from_ring_rad = Some(plane_alignment_dot.abs().acos());
    diagnostics.inclined_node_intersects_dense_ring = Some(ascending_in_band || descending_in_band);
    diagnostics.ascending_node_radius_host_radii = Some(nodes.ascending.radius_m / host_radius_m);
    diagnostics.descending_node_radius_host_radii = Some(nodes.descending.radius_m / host_radius_m);
    diagnostics.ascending_node_position_host_radii =
        Some((nodes.ascending.position_ring_local_m / host_radius_m).to_array());
    diagnostics.descending_node_position_host_radii =
        Some((nodes.descending.position_ring_local_m / host_radius_m).to_array());
    diagnostics.ascending_node_relative_velocity_m_s =
        Some(nodes.ascending.relative_velocity_ring_local_m_s.to_array());
    diagnostics.descending_node_relative_velocity_m_s =
        Some(nodes.descending.relative_velocity_ring_local_m_s.to_array());
    diagnostics.ascending_node_normal_velocity_m_s = Some(nodes.ascending.normal_velocity_m_s);
    diagnostics.descending_node_normal_velocity_m_s = Some(nodes.descending.normal_velocity_m_s);
    diagnostics.ascending_node_previous_time_seconds = Some(nodes.ascending.time_before_s);
    diagnostics.ascending_node_next_time_seconds = Some(nodes.ascending.time_after_s);
    diagnostics.descending_node_previous_time_seconds = Some(nodes.descending.time_before_s);
    diagnostics.descending_node_next_time_seconds = Some(nodes.descending.time_after_s);
    true
}

#[cfg(test)]
#[path = "encounters/tests.rs"]
mod tests;
