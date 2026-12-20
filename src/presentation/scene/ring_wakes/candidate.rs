use super::super::{
    appearance::RingMoonWakeUniform,
    ring_wake_diagnostics::RingWakeDiagnostics,
    ring_wake_field::{
        WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII, WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION,
        WAKE_CROSS_TRACK_SUPPORT_WIDTHS, WAKE_FLOW_LONGITUDINAL_PUSH_GAIN, WAKE_FLOW_MAP_STRENGTH,
        WAKE_FLOW_RADIAL_PUSH_GAIN, WAKE_FLOW_RESPONSE_FRACTION, WAKE_HEAD_SHOULDER_DENSITY_GAIN,
        WAKE_HEAD_SHOULDER_WIDTH_RADII, WAKE_MAX_SITE_DENSITY, WAKE_RECOVERY_START_FRACTION,
        WAKE_TEAR_TAPER_EXPONENT, WAKE_TEAR_TRAILING_SHOULDER_GAIN, WAKE_WING_ROOT_WIDTH_FRACTION,
        WAKE_WING_SITE_DENSITY_GAIN, WAKE_WING_WIDTH_GROWTH_END_PROGRESS, derive_ring_wake_field,
    },
    ring_wakes::encounters::{evaluate_ring_plane_contact_section, record_ring_plane_nodes},
    ring_wakes::math::{
        ACTIVE_WAKE_WEIGHT_EPSILON, CLOSE_DETAIL_END_HOST_RADII, CLOSE_DETAIL_START_HOST_RADII,
        PHYSICAL_SCALE_TOLERANCE, RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION,
        SCALE_MEASUREMENT_ROUNDOFF, coplanar_dot_floor, generated_ring_profile,
        orbit_intersects_ring, orbit_plane_normal, physical_radius_scale_factor,
        ring_plane_distance_weight, smoothstep01_f64,
    },
    state::PresentationState,
};
use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, BodyRecord, GRAVITATIONAL_CONSTANT, SandboxClock};
use bevy::math::{DQuat, DVec2, DVec3};
use bevy::prelude::{Query, Vec3, Vec4};
#[allow(clippy::too_many_arguments)]
pub(super) fn evaluate_one_wake(
    selected_body_index: Option<usize>,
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
) -> (RingMoonWakeUniform, RingWakeDiagnostics) {
    let Some(moon_index) = selected_body_index else {
        return (
            RingMoonWakeUniform::default(),
            RingWakeDiagnostics::default(),
        );
    };
    let Some(moon_link) = presentation.bodies.get(moon_index) else {
        return (
            RingMoonWakeUniform::default(),
            RingWakeDiagnostics {
                reason: "candidate_body_missing",
                ..RingWakeDiagnostics::default()
            },
        );
    };
    let mut diagnostics = RingWakeDiagnostics {
        candidate_body_id: Some(moon_link.body_id),
        reason: "candidate_not_eligible",
        ..RingWakeDiagnostics::default()
    };
    let Ok(moon) = body_records.get(moon_link.domain_entity) else {
        diagnostics.reason = "candidate_record_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(orbit) = moon.orbit else {
        diagnostics.reason = "candidate_orbit_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(profile) = generated_ring_profile(host) else {
        diagnostics.reason = "ring_profile_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    if !orbit_intersects_ring(orbit, profile.inner_radius_m, profile.outer_radius_m) {
        diagnostics.reason = "orbit_outside_dense_radial_band";
        return (RingMoonWakeUniform::default(), diagnostics);
    }

    let ring_normal = ring_frame * DVec3::Z;
    let orbit_normal = orbit_plane_normal(orbit);
    let plane_alignment = orbit_normal.dot(ring_normal).clamp(-1.0, 1.0);
    diagnostics.plane_alignment_dot = Some(plane_alignment);
    let plane_eligibility_reason =
        (plane_alignment.abs() < coplanar_dot_floor()).then_some("inclined_crossing_candidate");
    if moon.kind != BodyKind::MinorMoon || moon.parent != Some(host.id) {
        diagnostics.reason = "candidate_is_not_a_minor_moon_of_ring_host";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    let Some(envelope) = presentation
        .bodies
        .get(moon_index)
        .and_then(|body| body.interaction_envelope)
    else {
        diagnostics.reason = "interaction_envelope_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(moon_display_position) = presentation.display_positions.get(moon_index).copied()
    else {
        diagnostics.reason = "candidate_display_position_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(host_physical_position) = presentation.physical_positions_m.get(host_index).copied()
    else {
        diagnostics.reason = "ring_host_physical_position_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(moon_physical_position) = presentation.physical_positions_m.get(moon_index).copied()
    else {
        diagnostics.reason = "candidate_physical_position_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let Some(moon_display_radius) = presentation.display_radii.get(moon_index).copied() else {
        diagnostics.reason = "candidate_display_radius_missing";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    if !host_display_radius.is_finite() || host_display_radius <= 0.0 {
        diagnostics.reason = "ring_host_display_radius_invalid";
        return (RingMoonWakeUniform::default(), diagnostics);
    }

    let display_offset = moon_display_position - host_display_position;
    let physical_offset = moon_physical_position - host_physical_position;
    let orbital_scale_factor = moon_link.presentation_orbit_scale_factor;
    let host_radius_scale_factor = physical_radius_scale_factor(host_display_radius, host.radius_m);
    let moon_radius_scale_factor = physical_radius_scale_factor(moon_display_radius, moon.radius_m);
    diagnostics.orbital_scale_factor = Some(orbital_scale_factor);
    diagnostics.host_radius_scale_factor = Some(host_radius_scale_factor);
    diagnostics.moon_radius_scale_factor = Some(moon_radius_scale_factor);
    if !orbital_scale_factor.is_finite()
        || !host_radius_scale_factor.is_finite()
        || !moon_radius_scale_factor.is_finite()
        || host_radius_scale_factor <= 0.0
        || moon_radius_scale_factor <= 0.0
    {
        diagnostics.reason = "physical_orbital_mapping_unavailable";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    // Ring-host minor-moon orbits track the displayed host radius, which is
    // intentionally enlarged by PHYSICAL_RADIUS_MULTIPLIER. Compare that orbit
    // scale to its host-relative physical expectation, while keeping both body
    // radii anchored to physical scale.
    let expected_orbital_scale_factor =
        host_radius_scale_factor * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER;
    let orbital_scale_deviation =
        (orbital_scale_factor / expected_orbital_scale_factor - 1.0).abs();
    let scale_deviation = orbital_scale_deviation
        .max((host_radius_scale_factor - 1.0).abs())
        .max((moon_radius_scale_factor - 1.0).abs());
    diagnostics.scale_deviation = Some(scale_deviation);

    let ring_local_position_display = ring_frame.inverse() * display_offset.as_dvec3();
    let ring_local_position_host_radii = (ring_frame.inverse() * physical_offset) / host.radius_m;
    diagnostics.ring_local_position_display_units = Some(ring_local_position_display.to_array());
    diagnostics.ring_local_position_host_radii = Some(ring_local_position_host_radii.to_array());
    diagnostics.signed_ring_plane_distance_host_radii = Some(ring_local_position_host_radii.z);
    let spin_axis_system = DVec3::from_array(moon.spin.pole_system)
        .try_normalize()
        .unwrap_or(DVec3::Z);
    let spin_axis_ring_local = (ring_frame.inverse() * spin_axis_system)
        .try_normalize()
        .unwrap_or(DVec3::Z);
    diagnostics.spin_axis_ring_local = Some(spin_axis_ring_local.to_array());

    let proxy_equatorial_semiaxis_host_radii =
        f64::from(envelope.equatorial_semiaxis) * moon.radius_m / host.radius_m;
    let proxy_polar_semiaxis_host_radii =
        f64::from(envelope.polar_semiaxis) * moon.radius_m / host.radius_m;
    diagnostics.proxy_equatorial_semiaxis_host_radii = Some(proxy_equatorial_semiaxis_host_radii);
    diagnostics.proxy_polar_semiaxis_host_radii = Some(proxy_polar_semiaxis_host_radii);
    let proxy_center_ring_local_m = ring_local_position_host_radii * host.radius_m;
    let proxy_equatorial_semiaxis_m = proxy_equatorial_semiaxis_host_radii * host.radius_m;
    let proxy_polar_semiaxis_m = proxy_polar_semiaxis_host_radii * host.radius_m;
    let Some(contact_section) = evaluate_ring_plane_contact_section(
        proxy_center_ring_local_m,
        proxy_equatorial_semiaxis_m,
        proxy_polar_semiaxis_m,
        spin_axis_ring_local,
    ) else {
        diagnostics.reason = "ring_plane_contact_section_invalid";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    diagnostics.ring_plane_contact_section = Some(contact_section);

    let physical_offset_ring_local = ring_frame.inverse() * physical_offset;
    let shader_contact_section = if plane_eligibility_reason.is_some() {
        contact_section
    } else {
        let embedded_proxy_center = DVec3::new(
            physical_offset_ring_local.x,
            physical_offset_ring_local.y,
            0.0,
        );
        let Some(section) = evaluate_ring_plane_contact_section(
            embedded_proxy_center,
            proxy_equatorial_semiaxis_m,
            proxy_polar_semiaxis_m,
            spin_axis_ring_local,
        ) else {
            diagnostics.reason = "ring_plane_contact_section_invalid";
            return (RingMoonWakeUniform::default(), diagnostics);
        };
        section
    };
    let current_orbital_radius_m = physical_offset_ring_local.truncate().length();
    let local_circular_speed_m_s = if current_orbital_radius_m > 0.0 {
        (GRAVITATIONAL_CONSTANT * host.mass_kg / current_orbital_radius_m).sqrt()
    } else {
        0.0
    };
    let velocity_pair = match orbit
        .velocity_at_seconds_with_total_mass(host.mass_kg + moon.mass_kg, clock.elapsed_seconds())
    {
        Ok(velocity_system) => {
            let moon_velocity_ring_local = ring_frame.inverse() * velocity_system;
            let ring_velocity_ring_local = if current_orbital_radius_m > 0.0 {
                DVec3::new(
                    -physical_offset_ring_local.y / current_orbital_radius_m
                        * local_circular_speed_m_s,
                    physical_offset_ring_local.x / current_orbital_radius_m
                        * local_circular_speed_m_s,
                    0.0,
                )
            } else {
                DVec3::ZERO
            };
            Some((
                moon_velocity_ring_local,
                moon_velocity_ring_local - ring_velocity_ring_local,
            ))
        }
        Err(_) => None,
    };
    let Some((moon_velocity_ring_local, relative_velocity)) = velocity_pair else {
        diagnostics.reason = "orbital_velocity_unavailable";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    if !relative_velocity.is_finite() || !moon_velocity_ring_local.is_finite() {
        diagnostics.reason = "relative_velocity_invalid";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    diagnostics.relative_velocity_m_s = Some(relative_velocity.to_array());
    diagnostics.relative_speed_m_s = Some(relative_velocity.length());
    diagnostics.ring_normal_velocity_m_s = Some(relative_velocity.z);

    if let Some(reason) = plane_eligibility_reason {
        if !record_ring_plane_nodes(
            orbit,
            host.mass_kg + moon.mass_kg,
            host.mass_kg,
            ring_frame,
            clock.elapsed_seconds(),
            profile.inner_radius_m,
            profile.outer_radius_m,
            host.radius_m,
            plane_alignment,
            &mut diagnostics,
        ) {
            diagnostics.reason = "inclined_node_geometry_unavailable";
            return (RingMoonWakeUniform::default(), diagnostics);
        }

        if diagnostics.inclined_node_intersects_dense_ring == Some(false) {
            diagnostics.reason = "inclined_nodes_outside_dense_radial_band";
            return (RingMoonWakeUniform::default(), diagnostics);
        }
        if !scale_deviation.is_finite()
            || scale_deviation > PHYSICAL_SCALE_TOLERANCE + SCALE_MEASUREMENT_ROUNDOFF
        {
            diagnostics.reason = "physical_to_presentation_scale_mismatch";
            return (RingMoonWakeUniform::default(), diagnostics);
        }
        if !ring_visible {
            diagnostics.reason = "ring_hidden_in_current_local_context";
            return (RingMoonWakeUniform::default(), diagnostics);
        }
        diagnostics.reason = reason;
    }

    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let proxy_radius_m =
        proxy_equatorial_semiaxis_host_radii.max(proxy_polar_semiaxis_host_radii) * host.radius_m;
    let Some(field) = derive_ring_wake_field(
        proxy_radius_m,
        current_orbital_radius_m,
        relative_velocity.length(),
        local_circular_speed_m_s,
        moon.mass_kg,
        host.mass_kg,
        ring_width_m,
    ) else {
        diagnostics.reason = "wake_field_parameters_invalid";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    let effective_reach_host_radii = field.support_radius_m / host.radius_m;
    diagnostics.current_orbital_radius_host_radii = Some(field.orbital_radius_m / host.radius_m);
    diagnostics.hill_radius_host_radii = Some(field.hill_radius_m / host.radius_m);
    diagnostics.hill_extension_host_radii = Some(field.hill_extension_m / host.radius_m);
    diagnostics.leading_clearance_host_radii = Some(field.leading_clearance_m / host.radius_m);
    diagnostics.trailing_clearance_host_radii = Some(field.trailing_clearance_m / host.radius_m);
    diagnostics.cross_track_clearance_host_radii =
        Some(field.cross_track_clearance_m / host.radius_m);
    diagnostics.wing_radial_start_host_radii = Some(field.wing_radial_start_m / host.radius_m);
    diagnostics.wing_radial_end_host_radii = Some(field.wing_radial_end_m / host.radius_m);
    diagnostics.wing_half_width_host_radii = Some(field.wing_half_width_m / host.radius_m);
    diagnostics.wing_length_host_radii = Some(field.wing_length_m / host.radius_m);
    diagnostics.relative_speed_reference_m_s = Some(field.relative_speed_reference_m_s);
    diagnostics.speed_response_factor = Some(field.speed_response_factor);
    diagnostics.refill_time_orbits = Some(field.refill_time_orbits);
    diagnostics.refill_length_host_radii = Some(field.refill_length_m / host.radius_m);
    diagnostics.effective_reach_host_radii = Some(effective_reach_host_radii);

    let local_offset_display = ring_local_position_display - camera_ring_local.as_dvec3();
    let camera_distance_host_radii = local_offset_display.length() / f64::from(host_display_radius);
    let camera_distance_to_wake_support_host_radii =
        (camera_distance_host_radii - effective_reach_host_radii).max(0.0);
    diagnostics.camera_distance_to_wake_support_host_radii =
        Some(camera_distance_to_wake_support_host_radii);
    let camera_close_particle_weight = (1.0
        - smoothstep01_f64(
            (camera_distance_to_wake_support_host_radii - CLOSE_DETAIL_START_HOST_RADII)
                / (CLOSE_DETAIL_END_HOST_RADII - CLOSE_DETAIL_START_HOST_RADII),
        )) as f32;
    let close_particle_weight = camera_close_particle_weight;
    diagnostics.close_particle_weight = close_particle_weight;
    let ring_plane_weight = if plane_eligibility_reason.is_some() {
        let distance_m = ring_local_position_host_radii.z.abs() * host.radius_m;
        let contact_extent_m = contact_section.vertical_half_extent_m;
        let support_extent_m = field.support_radius_m.max(contact_extent_m);
        ring_plane_distance_weight(distance_m, contact_extent_m, support_extent_m) as f32
    } else {
        1.0
    };
    diagnostics.ring_plane_distance_weight = ring_plane_weight;
    let wake_weight = close_particle_weight * ring_plane_weight;
    if !scale_deviation.is_finite()
        || scale_deviation > PHYSICAL_SCALE_TOLERANCE + SCALE_MEASUREMENT_ROUNDOFF
    {
        diagnostics.reason = "physical_to_presentation_scale_mismatch";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    if !ring_visible {
        diagnostics.reason = "ring_hidden_in_current_local_context";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    if wake_weight <= ACTIVE_WAKE_WEIGHT_EPSILON {
        diagnostics.reason = "close_particle_detail_inactive";
        return (RingMoonWakeUniform::default(), diagnostics);
    }

    diagnostics.eligible = true;
    diagnostics.reason = if plane_eligibility_reason.is_some() {
        "inclined_2d_crossing_wake_active"
    } else {
        "eligible"
    };
    diagnostics.wake_weight = wake_weight;
    let display_per_host_radius = f64::from(host_display_radius) / host.radius_m;
    let proxy_equatorial_semiaxis_display =
        proxy_equatorial_semiaxis_host_radii * f64::from(host_display_radius);
    let proxy_polar_semiaxis_display =
        proxy_polar_semiaxis_host_radii * f64::from(host_display_radius);
    let effective_reach_display = field.support_radius_m * display_per_host_radius;
    let refill_length_display = field.refill_length_m * display_per_host_radius;
    let contact_section_display = Vec4::new(
        (shader_contact_section.center_offset_ring_local_m.x * display_per_host_radius) as f32,
        (shader_contact_section.center_offset_ring_local_m.y * display_per_host_radius) as f32,
        (shader_contact_section.parallel_semiaxis_m * display_per_host_radius) as f32,
        (shader_contact_section.perpendicular_semiaxis_m * display_per_host_radius) as f32,
    );
    let radial_axis = ring_local_position_display
        .truncate()
        .try_normalize()
        .unwrap_or(DVec2::X);
    let tangent_fallback = DVec2::new(-radial_axis.y, radial_axis.x);
    let moon_velocity_xy = moon_velocity_ring_local.truncate();
    let relative_velocity_xy = relative_velocity.truncate();
    let relative_speed_floor =
        moon_velocity_xy.length() * RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION;
    let baseline_axis = moon_velocity_xy.try_normalize().unwrap_or(tangent_fallback);
    let motion_axis_xy = if relative_velocity_xy.length() > relative_speed_floor {
        relative_velocity_xy.normalize()
    } else {
        baseline_axis
    };
    let motion_axis = Vec4::new(
        motion_axis_xy.x as f32,
        motion_axis_xy.y as f32,
        spin_axis_ring_local.x as f32,
        spin_axis_ring_local.y as f32,
    );
    let wing_basis = Vec4::new(
        radial_axis.x as f32,
        radial_axis.y as f32,
        -radial_axis.y as f32,
        radial_axis.x as f32,
    );
    let clearance_geometry = Vec4::new(
        (field.leading_clearance_m * display_per_host_radius) as f32,
        (field.trailing_clearance_m * display_per_host_radius) as f32,
        (field.cross_track_clearance_m * display_per_host_radius) as f32,
        ((proxy_polar_semiaxis_host_radii * host.radius_m
            + WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION * field.hill_extension_m)
            * display_per_host_radius) as f32,
    );
    let uniform = RingMoonWakeUniform {
        center_weight: ring_local_position_display.as_vec3().extend(wake_weight),
        shape_reach: Vec3::new(
            proxy_equatorial_semiaxis_display as f32,
            proxy_polar_semiaxis_display as f32,
            refill_length_display as f32,
        )
        .extend(effective_reach_display as f32),
        relative_velocity: relative_velocity
            .as_vec3()
            .extend(relative_velocity.length() as f32),
        contact_section: contact_section_display,
        clearance_geometry,
        clearance_profile: Vec4::new(
            WAKE_TEAR_TAPER_EXPONENT,
            WAKE_TEAR_TRAILING_SHOULDER_GAIN,
            WAKE_FLOW_RADIAL_PUSH_GAIN,
            WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
        ),
        motion_axis,
        wing_basis,
        wing_geometry: Vec4::new(
            (field.wing_radial_start_m * display_per_host_radius) as f32,
            (field.wing_radial_end_m * display_per_host_radius) as f32,
            (field.wing_half_width_m * display_per_host_radius) as f32,
            (field.wing_length_m * display_per_host_radius) as f32,
        ),
        wing_flow: Vec4::new(
            field.response_orbits as f32,
            WAKE_RECOVERY_START_FRACTION,
            WAKE_CROSS_TRACK_SUPPORT_WIDTHS,
            WAKE_WING_SITE_DENSITY_GAIN * field.speed_response_factor as f32,
        ),
        response_profile: Vec4::new(
            WAKE_WING_ROOT_WIDTH_FRACTION,
            WAKE_WING_WIDTH_GROWTH_END_PROGRESS,
            WAKE_FLOW_MAP_STRENGTH * field.speed_response_factor as f32,
            WAKE_FLOW_RESPONSE_FRACTION,
        ),
        site_profile: Vec4::new(
            WAKE_HEAD_SHOULDER_DENSITY_GAIN * field.speed_response_factor as f32,
            WAKE_HEAD_SHOULDER_WIDTH_RADII,
            WAKE_MAX_SITE_DENSITY,
            WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII,
        ),
    };
    diagnostics.record_shader_uniform(
        uniform,
        moon_display_position,
        camera_display_position,
        camera_view_direction,
        focal_pixels,
    );
    (uniform, diagnostics)
}
