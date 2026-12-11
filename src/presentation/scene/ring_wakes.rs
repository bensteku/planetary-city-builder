use super::{
    appearance::{RING_MOON_WAKE_SHADER_SLOTS, RingMoonWakeUniform},
    state::{PresentationBody, PresentationRing, PresentationState},
};
use crate::presentation::DisplayScale;
use crate::universe::{
    BodyId, BodyKind, BodyRecord, GRAVITATIONAL_CONSTANT, RingGenerationOutcome, SandboxClock,
};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::{Query, Vec3};

pub(in crate::presentation) const COPLANAR_PROGRADE_TOLERANCE_RAD: f64 = 0.1_f64.to_radians();
pub(in crate::presentation) const PHYSICAL_SCALE_TOLERANCE: f64 = 0.0;
pub(in crate::presentation) const SCALE_MEASUREMENT_ROUNDOFF: f64 = f32::EPSILON as f64 * 8.0;
const CLOSE_DETAIL_START_HOST_RADII: f64 = 0.45;
const CLOSE_DETAIL_END_HOST_RADII: f64 = 2.25;
const ACTIVE_WAKE_WEIGHT_EPSILON: f32 = 0.001;
pub(in crate::presentation) const HILL_EXTENSION_MULTIPLIER: f64 = 2.0;
pub(in crate::presentation) const MAX_HILL_EXTENSION_RING_WIDTH_FRACTION: f64 = 0.25;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct RingWakeDiagnostics {
    pub(in crate::presentation) candidate_body_id: Option<BodyId>,
    pub(in crate::presentation) eligible: bool,
    pub(in crate::presentation) reason: &'static str,
    pub(in crate::presentation) orbital_scale_factor: Option<f64>,
    pub(in crate::presentation) host_radius_scale_factor: Option<f64>,
    pub(in crate::presentation) moon_radius_scale_factor: Option<f64>,
    pub(in crate::presentation) scale_deviation: Option<f64>,
    pub(in crate::presentation) scale_tolerance: f64,
    pub(in crate::presentation) plane_alignment_dot: Option<f64>,
    pub(in crate::presentation) ring_local_position_display_units: Option<[f64; 3]>,
    pub(in crate::presentation) ring_local_position_host_radii: Option<[f64; 3]>,
    pub(in crate::presentation) spin_axis_ring_local: Option<[f64; 3]>,
    pub(in crate::presentation) proxy_equatorial_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) proxy_polar_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) relative_velocity_m_s: Option<[f64; 3]>,
    pub(in crate::presentation) relative_speed_m_s: Option<f64>,
    pub(in crate::presentation) camera_distance_to_wake_support_host_radii: Option<f64>,
    pub(in crate::presentation) close_particle_weight: f32,
    pub(in crate::presentation) effective_reach_host_radii: Option<f64>,
    pub(in crate::presentation) wake_weight: f32,
    pub(in crate::presentation) shader_slot_selected: bool,
    pub(in crate::presentation) high_motion_suppression_evaluated: bool,
    pub(in crate::presentation) high_motion_suppressed: bool,
}

impl Default for RingWakeDiagnostics {
    fn default() -> Self {
        Self {
            candidate_body_id: None,
            eligible: false,
            reason: "no_ring_intersecting_minor_moon",
            orbital_scale_factor: None,
            host_radius_scale_factor: None,
            moon_radius_scale_factor: None,
            scale_deviation: None,
            scale_tolerance: PHYSICAL_SCALE_TOLERANCE,
            plane_alignment_dot: None,
            ring_local_position_display_units: None,
            ring_local_position_host_radii: None,
            spin_axis_ring_local: None,
            proxy_equatorial_semiaxis_host_radii: None,
            proxy_polar_semiaxis_host_radii: None,
            relative_velocity_m_s: None,
            relative_speed_m_s: None,
            camera_distance_to_wake_support_host_radii: None,
            close_particle_weight: 0.0,
            effective_reach_host_radii: None,
            wake_weight: 0.0,
            shader_slot_selected: false,
            high_motion_suppression_evaluated: false,
            high_motion_suppressed: false,
        }
    }
}

/// Cache every minor moon orbiting each ring host. The camera-local shader budget is selected
/// independently at runtime, so system complexity does not limit candidate discovery.
pub(super) fn collect_wake_candidates(
    rings: &mut [PresentationRing],
    presentation_bodies: &[PresentationBody],
) {
    for ring in rings {
        ring.wake_body_indices.clear();
        ring.wake_body_indices.extend(
            presentation_bodies
                .iter()
                .enumerate()
                .filter(|(_, candidate)| {
                    candidate.parent_index == Some(ring.body_index)
                        && candidate.kind == BodyKind::MinorMoon
                })
                .map(|(index, _)| index),
        );
        ring.telemetry
            .moon_wakes
            .reserve(ring.wake_body_indices.len());
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn evaluate_ring_wakes(
    candidate_body_indices: &[usize],
    uniforms: &mut [RingMoonWakeUniform; RING_MOON_WAKE_SHADER_SLOTS],
    diagnostics: &mut Vec<RingWakeDiagnostics>,
    host_index: usize,
    host: &BodyRecord,
    host_display_position: Vec3,
    host_display_radius: f32,
    ring_frame: DQuat,
    camera_ring_local: Vec3,
    ring_visible: bool,
    clock: &SandboxClock,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) {
    uniforms.fill(RingMoonWakeUniform::default());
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
            ring_visible,
            clock,
            presentation,
            body_records,
        );
        let diagnostics_index = diagnostics.len();
        if wake_diagnostics.eligible {
            let relevance_weight = wake_diagnostics.close_particle_weight;
            let insertion_index = selected_weights[..selected_count]
                .iter()
                .position(|selected_weight| relevance_weight > *selected_weight)
                .unwrap_or(selected_count);

            if insertion_index < RING_MOON_WAKE_SHADER_SLOTS {
                if selected_count == RING_MOON_WAKE_SHADER_SLOTS {
                    let evicted_index = selected_diagnostic_indices[selected_count - 1];
                    diagnostics[evicted_index].reason = "eligible_but_outside_top_visible_wakes";
                    diagnostics[evicted_index].shader_slot_selected = false;
                } else {
                    selected_count += 1;
                }

                for slot in (insertion_index..selected_count - 1).rev() {
                    selected_weights[slot + 1] = selected_weights[slot];
                    selected_diagnostic_indices[slot + 1] = selected_diagnostic_indices[slot];
                    uniforms[slot + 1] = uniforms[slot];
                }
                selected_weights[insertion_index] = relevance_weight;
                selected_diagnostic_indices[insertion_index] = diagnostics_index;
                uniforms[insertion_index] = wake_uniform;
                wake_diagnostics.shader_slot_selected = true;
            } else {
                wake_diagnostics.reason = "eligible_but_outside_top_visible_wakes";
            }
        }
        diagnostics.push(wake_diagnostics);
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_one_wake(
    selected_body_index: Option<usize>,
    host_index: usize,
    host: &BodyRecord,
    host_display_position: Vec3,
    host_display_radius: f32,
    ring_frame: DQuat,
    camera_ring_local: Vec3,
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
    let plane_alignment = orbit_plane_normal(orbit).dot(ring_normal).clamp(-1.0, 1.0);
    diagnostics.plane_alignment_dot = Some(plane_alignment);
    let plane_eligibility_reason =
        (plane_alignment < coplanar_dot_floor()).then_some(if plane_alignment < 0.0 {
            "retrograde_orbit_deferred"
        } else {
            "inclined_passage_deferred"
        });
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
    let scale_deviation = (orbital_scale_factor - 1.0)
        .abs()
        .max((host_radius_scale_factor - 1.0).abs())
        .max((moon_radius_scale_factor - 1.0).abs());
    diagnostics.scale_deviation = Some(scale_deviation);
    if !orbital_scale_factor.is_finite()
        || !host_radius_scale_factor.is_finite()
        || !moon_radius_scale_factor.is_finite()
    {
        diagnostics.reason = "physical_orbital_mapping_unavailable";
        return (RingMoonWakeUniform::default(), diagnostics);
    }

    let ring_local_position_display = ring_frame.inverse() * display_offset.as_dvec3();
    let ring_local_position_host_radii = (ring_frame.inverse() * physical_offset) / host.radius_m;
    diagnostics.ring_local_position_display_units = Some(ring_local_position_display.to_array());
    diagnostics.ring_local_position_host_radii = Some(ring_local_position_host_radii.to_array());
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

    let relative_velocity = match orbit
        .velocity_at_seconds_with_total_mass(host.mass_kg + moon.mass_kg, clock.elapsed_seconds())
    {
        Ok(velocity_system) => {
            let moon_velocity_ring_local = ring_frame.inverse() * velocity_system;
            let physical_offset_ring_local = ring_frame.inverse() * physical_offset;
            let ring_plane_radius_m = physical_offset_ring_local.truncate().length();
            let ring_velocity_ring_local = if ring_plane_radius_m > 0.0 {
                let speed = (GRAVITATIONAL_CONSTANT * host.mass_kg / ring_plane_radius_m).sqrt();
                DVec3::new(
                    -physical_offset_ring_local.y / ring_plane_radius_m * speed,
                    physical_offset_ring_local.x / ring_plane_radius_m * speed,
                    0.0,
                )
            } else {
                DVec3::ZERO
            };
            Some(moon_velocity_ring_local - ring_velocity_ring_local)
        }
        Err(_) => None,
    };
    let Some(relative_velocity) = relative_velocity else {
        diagnostics.reason = "orbital_velocity_unavailable";
        return (RingMoonWakeUniform::default(), diagnostics);
    };
    if !relative_velocity.is_finite() {
        diagnostics.reason = "relative_velocity_invalid";
        return (RingMoonWakeUniform::default(), diagnostics);
    }
    diagnostics.relative_velocity_m_s = Some(relative_velocity.to_array());
    diagnostics.relative_speed_m_s = Some(relative_velocity.length());

    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let hill_radius_m = orbit.semi_major_axis_m * (moon.mass_kg / (3.0 * host.mass_kg)).cbrt();
    let proxy_radius_m =
        proxy_equatorial_semiaxis_host_radii.max(proxy_polar_semiaxis_host_radii) * host.radius_m;
    let hill_extension_m = (HILL_EXTENSION_MULTIPLIER * hill_radius_m)
        .min(MAX_HILL_EXTENSION_RING_WIDTH_FRACTION * ring_width_m);
    let effective_reach_host_radii = (proxy_radius_m + hill_extension_m.max(0.0)) / host.radius_m;
    diagnostics.effective_reach_host_radii = Some(effective_reach_host_radii);

    let local_offset_display = ring_local_position_display - camera_ring_local.as_dvec3();
    let camera_distance_host_radii = local_offset_display.length() / f64::from(host_display_radius);
    let camera_distance_to_wake_support_host_radii =
        (camera_distance_host_radii - effective_reach_host_radii).max(0.0);
    diagnostics.camera_distance_to_wake_support_host_radii =
        Some(camera_distance_to_wake_support_host_radii);
    let close_particle_weight = (1.0
        - smoothstep01_f64(
            (camera_distance_to_wake_support_host_radii - CLOSE_DETAIL_START_HOST_RADII)
                / (CLOSE_DETAIL_END_HOST_RADII - CLOSE_DETAIL_START_HOST_RADII),
        )) as f32;
    diagnostics.close_particle_weight = close_particle_weight;
    if let Some(reason) = plane_eligibility_reason {
        diagnostics.reason = reason;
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
    if close_particle_weight <= ACTIVE_WAKE_WEIGHT_EPSILON {
        diagnostics.reason = "close_particle_detail_inactive";
        return (RingMoonWakeUniform::default(), diagnostics);
    }

    diagnostics.eligible = true;
    diagnostics.reason = "eligible";
    diagnostics.wake_weight = close_particle_weight;
    let proxy_equatorial_semiaxis_display =
        proxy_equatorial_semiaxis_host_radii * f64::from(host_display_radius);
    let proxy_polar_semiaxis_display =
        proxy_polar_semiaxis_host_radii * f64::from(host_display_radius);
    let hill_extension_display =
        (hill_extension_m.max(0.0) / host.radius_m) * f64::from(host_display_radius);
    let effective_reach_display = effective_reach_host_radii * f64::from(host_display_radius);
    let uniform = RingMoonWakeUniform {
        center_weight: ring_local_position_display
            .as_vec3()
            .extend(close_particle_weight),
        shape_reach: Vec3::new(
            proxy_equatorial_semiaxis_display as f32,
            proxy_polar_semiaxis_display as f32,
            hill_extension_display as f32,
        )
        .extend(effective_reach_display as f32),
        spin_axis: spin_axis_ring_local.as_vec3().extend(0.0),
        relative_velocity: relative_velocity
            .as_vec3()
            .extend(relative_velocity.length() as f32),
    };
    (uniform, diagnostics)
}

fn generated_ring_profile(body: &BodyRecord) -> Option<&crate::universe::RingSystemProfile> {
    match body.ring_generation.as_ref()? {
        RingGenerationOutcome::Generated { profile, .. } => Some(profile),
        RingGenerationOutcome::NoOccurrence { .. }
        | RingGenerationOutcome::NoStableRegion { .. } => None,
    }
}

fn orbit_intersects_ring(
    orbit: crate::universe::OrbitElements,
    inner_radius_m: f64,
    outer_radius_m: f64,
) -> bool {
    let periapsis_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
    let apoapsis_m = orbit.semi_major_axis_m * (1.0 + orbit.eccentricity);
    periapsis_m <= outer_radius_m && apoapsis_m >= inner_radius_m
}

fn orbit_plane_normal(orbit: crate::universe::OrbitElements) -> DVec3 {
    let (sin_node, cos_node) = orbit.longitude_ascending_node_rad.sin_cos();
    let (sin_inclination, cos_inclination) = orbit.inclination_rad.sin_cos();
    DVec3::new(
        sin_node * sin_inclination,
        -cos_node * sin_inclination,
        cos_inclination,
    )
    .normalize_or_zero()
}

fn coplanar_dot_floor() -> f64 {
    COPLANAR_PROGRADE_TOLERANCE_RAD.cos()
}

fn smoothstep01_f64(value: f64) -> f64 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn physical_radius_scale_factor(display_radius: f32, physical_radius_m: f64) -> f64 {
    let physical_radius_display = physical_radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT
        * DisplayScale::PHYSICAL_RADIUS_MULTIPLIER;
    f64::from(display_radius) / physical_radius_display
}
