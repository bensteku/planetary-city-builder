use crate::presentation::scene::{
    RingPresentationTelemetry, RingWakeDiagnostics, SCALE_MEASUREMENT_ROUNDOFF,
};
use crate::universe::{BodyRecord, RingGenerationOutcome};
use serde_json::{Value, json};

pub(super) fn to_json(
    telemetry: &RingPresentationTelemetry,
    body: &BodyRecord,
    effective_ring_time_rate: f64,
) -> Value {
    let reference_mean_motion_rad_s = match body.ring_generation.as_ref() {
        Some(RingGenerationOutcome::Generated { profile, .. }) => {
            Some(profile.reference_mean_motion_rad_s)
        }
        _ => None,
    };
    let minor_moon_wakes = telemetry
        .moon_wakes
        .iter()
        .filter(|wake| wake.candidate_body_id.is_some())
        .map(wake_to_json)
        .collect::<Vec<_>>();
    let shader_selected_wake_count = telemetry
        .moon_wakes
        .iter()
        .filter(|wake| wake.shader_slot_selected)
        .count();
    let result = json!({
        "display_inner_radius": telemetry.display_inner_radius,
        "display_outer_radius": telemetry.display_outer_radius,
        "physical_reference_mean_motion_rad_s": reference_mean_motion_rad_s,
        "physical_reference_orbital_period_seconds": reference_mean_motion_rad_s.map(|rate| std::f64::consts::TAU / rate),
        "presentation_time_rate_sim_seconds_per_real_second": effective_ring_time_rate,
        "visual_reference_phase_rate_rad_s": reference_mean_motion_rad_s.map(|rate| rate * effective_ring_time_rate),
        "lod_weights": {
            "distant": telemetry.lod_weights[0],
            "intermediate": telemetry.lod_weights[1],
            "close": telemetry.lod_weights[2]
        },
        "projected_width_px": telemetry.projected_width_px,
        "projected_grain_size_px": telemetry.projected_grain_size_px,
        "close_detail_weight_at_nearest_ring_patch": telemetry.close_detail_weight,
        "close_particle_size_px": telemetry.close_particle_size_px,
        "close_patch_distance_display": telemetry.close_patch_distance_display,
        "particle_detail_tier_weights": telemetry.detail_tier_weights,
        "particle_detail_tier_size_px": telemetry.detail_tier_size_px,
        "parent_particle_weight": telemetry.parent_particle_weight,
        "child_particle_weight": telemetry.child_particle_weight,
        "parent_particle_size_px": telemetry.parent_particle_size_px,
        "child_particle_size_px": telemetry.child_particle_size_px,
        "procedural_particle_layer_active": telemetry.procedural_particle_layer_active,
        "view_plane_cosine": telemetry.view_plane_cosine,
        "stellar_plane_incidence": telemetry.stellar_plane_incidence,
        "shadow_source_count": telemetry.shadow_source_count,
        "ringshine_gain": telemetry.ringshine_gain,
        "motion_detail_visibility": telemetry.motion_detail_visibility,
        "differential_phase_span_rad": telemetry.differential_phase_span_rad,
        "differential_shear_cells_per_pixel": telemetry.differential_shear_cells_per_pixel,
        "phase_table_quality": telemetry.phase_table_quality,
        "screen_motion_visibility": telemetry.screen_motion_visibility,
        "differential_motion_weight": telemetry.differential_motion_weight,
        "phase_at_inner_rad": telemetry.phase_inner_rad,
        "phase_at_middle_rad": telemetry.phase_middle_rad,
        "phase_at_outer_rad": telemetry.phase_outer_rad,
        "minor_moon_wake_count": minor_moon_wakes.len(),
        "shader_selected_wake_count": shader_selected_wake_count,
        "minor_moon_wakes": minor_moon_wakes
    });
    result
}

fn wake_to_json(wake: &RingWakeDiagnostics) -> Value {
    let ascending_node = json!({
        "radius_host_radii": wake.ascending_node_radius_host_radii,
        "position_host_radii": wake.ascending_node_position_host_radii,
        "relative_velocity_m_s": wake.ascending_node_relative_velocity_m_s,
        "normal_velocity_m_s": wake.ascending_node_normal_velocity_m_s,
        "previous_time_seconds": wake.ascending_node_previous_time_seconds,
        "next_time_seconds": wake.ascending_node_next_time_seconds
    });
    let descending_node = json!({
        "radius_host_radii": wake.descending_node_radius_host_radii,
        "position_host_radii": wake.descending_node_position_host_radii,
        "relative_velocity_m_s": wake.descending_node_relative_velocity_m_s,
        "normal_velocity_m_s": wake.descending_node_normal_velocity_m_s,
        "previous_time_seconds": wake.descending_node_previous_time_seconds,
        "next_time_seconds": wake.descending_node_next_time_seconds
    });
    let inclined_node_geometry = json!({
        "inclination_from_ring_rad": wake.inclination_from_ring_rad,
        "signed_ring_plane_distance_host_radii": wake.signed_ring_plane_distance_host_radii,
        "ring_normal_velocity_m_s": wake.ring_normal_velocity_m_s,
        "intersects_dense_ring": wake.inclined_node_intersects_dense_ring,
        "ascending": ascending_node,
        "descending": descending_node
    });
    let ring_plane_contact_section = wake.ring_plane_contact_section.map(|section| {
        json!({
            "intersects_ring_plane": section.intersects_ring_plane,
            "center_offset_ring_local_m": section.center_offset_ring_local_m.to_array(),
            "semiaxis_parallel_to_spin_projection_m": section.parallel_semiaxis_m,
            "semiaxis_perpendicular_to_spin_projection_m": section.perpendicular_semiaxis_m,
            "parallel_axis_ring_local_xy": section.parallel_axis_ring_local.to_array(),
            "signed_plane_offset_m": section.signed_plane_offset_m,
            "ellipsoid_vertical_half_extent_m": section.vertical_half_extent_m
        })
    });
    let mut output = json!({
        "candidate_body_id": wake.candidate_body_id,
        "eligible": wake.eligible,
        "reason": wake.reason,
        "orbital_scale_factor": wake.orbital_scale_factor,
        "host_radius_scale_factor": wake.host_radius_scale_factor,
        "moon_radius_scale_factor": wake.moon_radius_scale_factor,
        "scale_deviation": wake.scale_deviation,
        "scale_match_weight": wake.scale_match_weight,
        "scale_tolerance": wake.scale_tolerance,
        "scale_measurement_roundoff_epsilon": SCALE_MEASUREMENT_ROUNDOFF,
        "orbit_plane_alignment_dot": wake.plane_alignment_dot,
        "inclined_node_geometry": inclined_node_geometry,
        "ring_plane_contact_section": ring_plane_contact_section,
        "ring_local_position_display_units": wake.ring_local_position_display_units,
        "ring_local_position_host_radii": wake.ring_local_position_host_radii,
        "spin_axis_ring_local": wake.spin_axis_ring_local,
        "proxy_equatorial_semiaxis_host_radii": wake.proxy_equatorial_semiaxis_host_radii,
        "proxy_polar_semiaxis_host_radii": wake.proxy_polar_semiaxis_host_radii,
        "current_orbital_radius_host_radii": wake.current_orbital_radius_host_radii
    });
    let Value::Object(details) = json!({
        "directional_clearance_and_wing_host_radii": {
            "hill_radius": wake.hill_radius_host_radii,
            "hill_extension": wake.hill_extension_host_radii,
            "leading_clearance": wake.leading_clearance_host_radii,
            "trailing_clearance": wake.trailing_clearance_host_radii,
            "cross_track_clearance": wake.cross_track_clearance_host_radii,
            "wing_radial_start": wake.wing_radial_start_host_radii,
            "wing_radial_end": wake.wing_radial_end_host_radii,
            "wing_half_width": wake.wing_half_width_host_radii,
            "wing_length": wake.wing_length_host_radii
        },
        "relative_velocity_m_s": wake.relative_velocity_m_s,
        "relative_speed_m_s": wake.relative_speed_m_s,
        "relative_speed_reference_m_s": wake.relative_speed_reference_m_s,
        "speed_response_factor": wake.speed_response_factor,
        "refill_time_orbits": wake.refill_time_orbits,
        "refill_length_host_radii": wake.refill_length_host_radii,
        "camera_distance_to_wake_support_host_radii": wake.camera_distance_to_wake_support_host_radii,
        "close_particle_weight": wake.close_particle_weight,
        "ring_plane_distance_weight": wake.ring_plane_distance_weight,
        "effective_reach_host_radii": wake.effective_reach_host_radii,
        "wake_weight": wake.wake_weight,
        "shader_uniform_center_display_units": wake.shader_uniform_center_display_units,
        "shader_uniform_semiaxes_display_units": wake.shader_uniform_semiaxes_display_units,
        "shader_field_display_units": {
            "proxy_semiaxes": wake.shader_uniform_semiaxes_display_units,
            "flow_recovery_length": wake.shader_uniform_refill_length_display_units,
            "directional_clearance_geometry": wake.shader_uniform_clearance_geometry_display_units,
            "contact_section": wake.shader_uniform_contact_section_display_units,
            "clearance_profile": wake.shader_uniform_clearance_profile,
            "motion_axis": wake.shader_uniform_motion_axis,
            "wing_basis": wake.shader_uniform_wing_basis,
            "wing_geometry": wake.shader_uniform_wing_geometry_display_units,
            "wing_flow": wake.shader_uniform_wing_flow,
            "response_profile": wake.shader_uniform_response_profile,
            "site_profile": wake.shader_uniform_site_profile,
            "wake_support_radius": wake.shader_wake_support_radius_display_units
        },
        "shader_proxy_diameter_display_units": wake.shader_proxy_diameter_display_units,
        "shader_proxy_diameter_px_spherical_estimate": wake.shader_proxy_diameter_px_spherical_estimate,
        "shader_wake_support_diameter_px_spherical_estimate": wake.shader_wake_support_diameter_px_spherical_estimate,
        "shader_slot_selected": wake.shader_slot_selected,
        "high_motion_suppression": {
            "evaluated": wake.high_motion_suppression_evaluated,
            "suppressed": wake.high_motion_suppressed
        }
    }) else {
        unreachable!("wake diagnostic details are a JSON object")
    };
    output
        .as_object_mut()
        .expect("wake diagnostics are a JSON object")
        .extend(details);
    output
}
