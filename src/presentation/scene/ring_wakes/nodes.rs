use super::super::appearance::RingMoonWakePatchUniform;
use crate::universe::{
    BodyRecord, GRAVITATIONAL_CONSTANT, RingSystemProfile, SandboxClock, orbital_plane_crossings,
};
use bevy::math::{DQuat, DVec2, DVec3};
use bevy::prelude::Vec4;

const MINIMUM_INCLINATION_SINE: f64 = 1.0e-8;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct InclinedWakeTuning {
    pub(in crate::presentation) inclination_fade_sine_scale: f64,
    pub(in crate::presentation) minimum_inclination_weight: f64,
    pub(in crate::presentation) approach_refill_fraction: f64,
    pub(in crate::presentation) approach_minimum_proxy_radii: f64,
    pub(in crate::presentation) approach_ring_width_cap: f64,
    pub(in crate::presentation) downstream_refill_fraction: f64,
    pub(in crate::presentation) downstream_minimum_proxy_radii: f64,
    pub(in crate::presentation) downstream_ring_width_cap: f64,
    pub(in crate::presentation) cross_track_clearance_multiplier: f64,
    pub(in crate::presentation) cross_track_minimum_proxy_radii: f64,
    pub(in crate::presentation) cross_track_ring_width_cap: f64,
    pub(in crate::presentation) maximum_height_hill_fraction: f64,
    pub(in crate::presentation) maximum_height_half_width_fraction: f64,
    pub(in crate::presentation) maximum_height_ring_width_fraction: f64,
    pub(in crate::presentation) approach_time_factor: f64,
    pub(in crate::presentation) maximum_decay_orbits: f64,
    pub(in crate::presentation) downstream_cutoff_decay_times: f64,
    pub(in crate::presentation) wave_cycles: f32,
    pub(in crate::presentation) tail_decay_exponent: f32,
    pub(in crate::presentation) minimum_patch_activity: f32,
    pub(in crate::presentation) approach_fade_end_fraction: f32,
    pub(in crate::presentation) downstream_fade_start_fraction: f32,
    pub(in crate::presentation) cross_track_fade_start_fraction: f32,
    pub(in crate::presentation) tail_decay_gain: f32,
}

pub(in crate::presentation) const INCLINED_WAKE_TUNING: InclinedWakeTuning = InclinedWakeTuning {
    inclination_fade_sine_scale: 0.08,
    minimum_inclination_weight: 0.001,
    approach_refill_fraction: 0.35,
    approach_minimum_proxy_radii: 3.0,
    approach_ring_width_cap: 0.18,
    downstream_refill_fraction: 0.65,
    downstream_minimum_proxy_radii: 3.0,
    downstream_ring_width_cap: 0.30,
    cross_track_clearance_multiplier: 2.5,
    cross_track_minimum_proxy_radii: 2.0,
    cross_track_ring_width_cap: 0.12,
    maximum_height_hill_fraction: 0.25,
    maximum_height_half_width_fraction: 0.06,
    maximum_height_ring_width_fraction: 0.025,
    approach_time_factor: 1.5,
    maximum_decay_orbits: 0.2,
    downstream_cutoff_decay_times: 7.0,
    wave_cycles: 2.0,
    tail_decay_exponent: 1.5,
    minimum_patch_activity: 0.001,
    approach_fade_end_fraction: 0.65,
    downstream_fade_start_fraction: 0.75,
    cross_track_fade_start_fraction: 0.72,
    tail_decay_gain: 0.9,
};

#[cfg(feature = "dev-control")]
pub(in crate::presentation) const INCLINATION_FADE_SINE: f64 =
    INCLINED_WAKE_TUNING.inclination_fade_sine_scale;
#[cfg(feature = "dev-control")]
pub(in crate::presentation) const MAXIMUM_DECAY_ORBITS: f64 =
    INCLINED_WAKE_TUNING.maximum_decay_orbits;

#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct NodeWakeDiagnostics {
    pub(in crate::presentation) radius_host_radii: Option<f64>,
    pub(in crate::presentation) in_ring_band: bool,
    pub(in crate::presentation) time_from_crossing_seconds: Option<f64>,
    pub(in crate::presentation) normal_velocity_m_s: Option<f64>,
    pub(in crate::presentation) ascending: Option<bool>,
    pub(in crate::presentation) patch_active: bool,
    pub(in crate::presentation) patch_selected: bool,
    pub(in crate::presentation) patch_activity: f32,
    pub(in crate::presentation) patch_extent_display_units: Option<[f32; 4]>,
}

pub(in crate::presentation) fn relative_inclination_weight(
    orbit_normal: DVec3,
    ring_normal: DVec3,
) -> (f64, f64) {
    let sine = orbit_normal.cross(ring_normal).length().clamp(0.0, 1.0);
    let weight = if sine <= MINIMUM_INCLINATION_SINE {
        0.0
    } else {
        1.0 - (-(sine / INCLINED_WAKE_TUNING.inclination_fade_sine_scale).powi(2)).exp()
    };
    (sine, weight)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::presentation) fn build_node_wake_patches(
    orbit: crate::universe::OrbitElements,
    moon: &BodyRecord,
    host: &BodyRecord,
    profile: &RingSystemProfile,
    proxy_radius_m: f64,
    host_display_radius: f32,
    ring_frame: DQuat,
    camera_ring_local: bevy::prelude::Vec3,
    current_plane_height_m: f64,
    clock: &SandboxClock,
) -> (
    [RingMoonWakePatchUniform; 2],
    [NodeWakeDiagnostics; 2],
    f64,
    f64,
) {
    let ring_normal = ring_frame * DVec3::Z;
    let orbit_normal = orbit_plane_normal(orbit);
    let (inclination_sine, inclination_weight) =
        relative_inclination_weight(orbit_normal, ring_normal);
    let mut patches = [RingMoonWakePatchUniform::default(); 2];
    let mut diagnostics = [NodeWakeDiagnostics::default(); 2];
    if inclination_weight <= INCLINED_WAKE_TUNING.minimum_inclination_weight {
        return (patches, diagnostics, inclination_sine, inclination_weight);
    }
    let Some(crossings) = orbital_plane_crossings(
        orbit,
        host.mass_kg + moon.mass_kg,
        ring_normal,
        clock.elapsed_seconds(),
    ) else {
        return (patches, diagnostics, inclination_sine, inclination_weight);
    };
    let display_per_meter = f64::from(host_display_radius) / host.radius_m;
    let ring_width_m = profile.outer_radius_m - profile.inner_radius_m;
    let ring_frame_inverse = ring_frame.inverse();
    let camera_xy = DVec2::new(
        f64::from(camera_ring_local.x),
        f64::from(camera_ring_local.y),
    );
    let host_display_radius = f64::from(host_display_radius);

    for (node_index, crossing) in crossings.into_iter().enumerate() {
        let in_ring_band = crossing.radius_m >= profile.inner_radius_m
            && crossing.radius_m <= profile.outer_radius_m;
        diagnostics[node_index] = NodeWakeDiagnostics {
            radius_host_radii: Some(crossing.radius_m / host.radius_m),
            in_ring_band,
            time_from_crossing_seconds: Some(crossing.time_from_crossing_s),
            normal_velocity_m_s: Some(crossing.normal_velocity_m_s),
            ascending: Some(crossing.ascending),
            ..NodeWakeDiagnostics::default()
        };
        if !in_ring_band {
            continue;
        }

        let center_ring_local_m = ring_frame_inverse * crossing.position_m;
        let radius_in_plane_m = center_ring_local_m.truncate().length();
        let Some(radial) = center_ring_local_m.truncate().try_normalize() else {
            continue;
        };
        let circular_speed_m_s = (GRAVITATIONAL_CONSTANT * host.mass_kg / radius_in_plane_m).sqrt();
        let ring_velocity = DVec3::new(
            -radial.y * circular_speed_m_s,
            radial.x * circular_speed_m_s,
            0.0,
        );
        let relative_velocity = ring_frame_inverse * crossing.velocity_m_s - ring_velocity;
        let relative_speed = relative_velocity.length();
        let Some(field) = super::super::ring_wake_field::derive_ring_wake_field(
            proxy_radius_m,
            crossing.radius_m,
            relative_speed,
            circular_speed_m_s,
            moon.mass_kg,
            host.mass_kg,
            ring_width_m,
        ) else {
            continue;
        };

        let projected_relative = relative_velocity.truncate();
        let tail = (-projected_relative)
            .try_normalize()
            .or_else(|| {
                (-(ring_frame_inverse * crossing.velocity_m_s))
                    .truncate()
                    .try_normalize()
            })
            .unwrap_or(DVec2::new(-radial.y, radial.x));
        let cross = DVec2::new(-tail.y, tail.x);
        let radial_margin_m = (crossing.radius_m - profile.inner_radius_m)
            .min(profile.outer_radius_m - crossing.radius_m)
            .max(0.0);
        let maximum_radial_reach_m = (field.refill_length_m
            * INCLINED_WAKE_TUNING.downstream_refill_fraction)
            .max(proxy_radius_m * INCLINED_WAKE_TUNING.downstream_minimum_proxy_radii)
            * tail.dot(radial).abs()
            + (field.cross_track_clearance_m
                * INCLINED_WAKE_TUNING.cross_track_clearance_multiplier)
                .max(proxy_radius_m * INCLINED_WAKE_TUNING.cross_track_minimum_proxy_radii)
                * cross.dot(radial).abs();
        let band_scale = (radial_margin_m / maximum_radial_reach_m.max(1.0e-9)).clamp(0.0, 1.0);
        if band_scale <= 0.0 {
            continue;
        }
        let approach_m = (field.refill_length_m * INCLINED_WAKE_TUNING.approach_refill_fraction)
            .max(proxy_radius_m * INCLINED_WAKE_TUNING.approach_minimum_proxy_radii)
            .min(ring_width_m * INCLINED_WAKE_TUNING.approach_ring_width_cap)
            * band_scale;
        let downstream_m = (field.refill_length_m
            * INCLINED_WAKE_TUNING.downstream_refill_fraction)
            .max(proxy_radius_m * INCLINED_WAKE_TUNING.downstream_minimum_proxy_radii)
            .min(ring_width_m * INCLINED_WAKE_TUNING.downstream_ring_width_cap)
            * band_scale;
        let half_width_m = (field.cross_track_clearance_m
            * INCLINED_WAKE_TUNING.cross_track_clearance_multiplier)
            .max(proxy_radius_m * INCLINED_WAKE_TUNING.cross_track_minimum_proxy_radii)
            .min(ring_width_m * INCLINED_WAKE_TUNING.cross_track_ring_width_cap)
            * band_scale;
        let maximum_height_m = (field.hill_extension_m
            * INCLINED_WAKE_TUNING.maximum_height_hill_fraction)
            .min(half_width_m * INCLINED_WAKE_TUNING.maximum_height_half_width_fraction)
            .min(ring_width_m * INCLINED_WAKE_TUNING.maximum_height_ring_width_fraction)
            * field.speed_response_factor
            * band_scale;
        let center_xy = center_ring_local_m.truncate();
        let camera_plane_offset_m = center_xy - camera_xy / display_per_meter;
        let camera_height_m = f64::from(camera_ring_local.z) / display_per_meter;
        let camera_distance_m =
            (camera_plane_offset_m.length_squared() + camera_height_m.powi(2)).sqrt();
        let support_radius_m = approach_m.max(downstream_m).hypot(half_width_m);
        let camera_weight = 1.0
            - smoothstep(
                0.45 * host_display_radius / display_per_meter,
                2.25 * host_display_radius / display_per_meter,
                (camera_distance_m - support_radius_m).max(0.0),
            );
        let event_duration_s = ((approach_m + downstream_m)
            / relative_speed.max(circular_speed_m_s * 0.05))
        .max(1.0e-3);
        let local_period_s = std::f64::consts::TAU * crossing.radius_m.powf(1.5)
            / (GRAVITATIONAL_CONSTANT * host.mass_kg).sqrt();
        let approach_time_s = (event_duration_s * INCLINED_WAKE_TUNING.approach_time_factor)
            .min(local_period_s * 0.1)
            .max(1.0e-3);
        let decay_time_s = (event_duration_s * 4.0)
            .min(local_period_s * INCLINED_WAKE_TUNING.maximum_decay_orbits)
            .max(approach_time_s);
        let seconds = crossing.time_from_crossing_s;
        let temporal_weight = if seconds < 0.0 {
            if seconds.abs() > approach_time_s * 4.0 {
                0.0
            } else {
                let height_scale_m = (maximum_height_m * 3.0).max(proxy_radius_m * 2.0);
                (-(seconds / approach_time_s).powi(2)
                    - 0.5 * (current_plane_height_m / height_scale_m).powi(2))
                .exp()
            }
        } else if seconds > decay_time_s * INCLINED_WAKE_TUNING.downstream_cutoff_decay_times {
            0.0
        } else {
            (-seconds / decay_time_s).exp()
        };
        let activity = (inclination_weight * temporal_weight * camera_weight) as f32;
        if !activity.is_finite() || activity <= INCLINED_WAKE_TUNING.minimum_patch_activity {
            continue;
        }

        let center_display = center_xy * display_per_meter;
        let approach_display = (approach_m * display_per_meter) as f32;
        let downstream_display = (downstream_m * display_per_meter) as f32;
        let half_width_display = (half_width_m * display_per_meter) as f32;
        let height_display = (maximum_height_m * display_per_meter) as f32;
        patches[node_index] = RingMoonWakePatchUniform {
            center_activity: Vec4::new(
                center_display.x as f32,
                center_display.y as f32,
                activity,
                if crossing.ascending { 1.0 } else { -1.0 },
            ),
            basis: Vec4::new(tail.x as f32, tail.y as f32, cross.x as f32, cross.y as f32),
            extent_height: Vec4::new(
                approach_display,
                downstream_display,
                half_width_display,
                height_display,
            ),
            profile: Vec4::new(
                INCLINED_WAKE_TUNING.wave_cycles,
                (seconds / decay_time_s * std::f64::consts::TAU) as f32,
                (approach_m / (approach_m + downstream_m)) as f32,
                INCLINED_WAKE_TUNING.tail_decay_exponent,
            ),
        };
        diagnostics[node_index].patch_active = true;
        diagnostics[node_index].patch_activity = activity;
        diagnostics[node_index].patch_extent_display_units = Some([
            approach_display,
            downstream_display,
            half_width_display,
            height_display,
        ]);
    }
    (patches, diagnostics, inclination_sine, inclination_weight)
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

fn smoothstep(edge0: f64, edge1: f64, value: f64) -> f64 {
    let amount = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}
