use super::ring_motion::evaluate_ring_phases;
use super::{
    appearance::{
        RING_GRAIN_SPACING_SCALE, RING_MOON_WAKE_PATCH_SLOTS, RING_MOON_WAKE_SHADER_SLOTS,
        RING_PARTICLE_DIAMETER_SCALE, RingDisplayMaterial, RingDisplayUniform,
        RingMoonWakePatchUniform, RingMoonWakeUniform, SolarMappedMaterial,
    },
    geometry::smoothstep01,
    navigation::vertical_fov,
    ring_lighting::ring_lighting_uniform,
    ring_motion::RingMotionClock,
    ring_wakes::evaluate_ring_wakes,
    ring_wakes::nodes::INCLINED_WAKE_TUNING,
    state::{
        PresentationState, PrimaryWindowSingle, RingPresentationTelemetry, RingProxy,
        RingWakePatchProxy, SceneCameraSingle,
    },
};
use crate::presentation::{DisplayScale, navigation::NavigationState};
use crate::universe::{
    BodyRecord, MAX_STARS, RingGenerationOutcome, RingSystemProfile, SandboxClock,
};
use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;

const INTERMEDIATE_START_PX: f32 = 8.0;
const INTERMEDIATE_FULL_PX: f32 = 40.0;
// Mirror the shader thresholds, measured in each active coarser tier's diameters.
const PARTICLE_DETAIL_SPLIT_START_DIAMETERS: [f32; 4] = [200.0, 100.0, 80.0, 60.0];
const PARTICLE_DETAIL_SPLIT_FULL_DIAMETERS: [f32; 4] = [40.0, 20.0, 16.0, 12.0];
// Mirror the shader's narrower active blend band within each tier split.
const PARTICLE_DETAIL_BLEND_WEIGHT_START: f32 = 0.15;
const PARTICLE_DETAIL_BLEND_WEIGHT_END: f32 = 0.85;
const PARTICLE_DETAIL_TIER_SPACING_SCALES: [f32; 5] = [1.0, 0.2, 0.04, 0.008, 0.0016];
const CLOSE_DETAIL_PROXIMITY_START_HOST_RADII: f32 = 0.45;
const CLOSE_DETAIL_PROXIMITY_END_HOST_RADII: f32 = 2.25;
const SHEAR_DETAIL_FULL_CELLS_PER_PIXEL: f32 = 0.9;
const SHEAR_DETAIL_START_CELLS_PER_PIXEL: f32 = 0.35;
#[allow(clippy::too_many_arguments)]
pub(super) fn update_ring_proxies(
    ring_motion_clock: Res<RingMotionClock>,
    clock: Res<SandboxClock>,
    navigation: Res<NavigationState>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut ring_materials: ResMut<Assets<RingDisplayMaterial>>,
    mut solar_materials: ResMut<Assets<SolarMappedMaterial>>,
    mut ring_proxies: Query<
        (&RingProxy, &mut Transform, &mut Visibility),
        Without<RingWakePatchProxy>,
    >,
    mut ring_wake_patch_proxies: Query<
        (&RingWakePatchProxy, &mut Transform, &mut Visibility),
        Without<RingProxy>,
    >,
) {
    let (camera, _, projection) = *camera;
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let viewport_height = viewport.y as f32;
    let viewport_diagonal_px = Vec2::new(viewport.x as f32, viewport_height).length();
    let camera_transform = navigation.pose.transform();
    let camera_position = camera_transform.translation;
    let view_direction = camera_transform.forward().as_vec3();
    let focal_pixels = viewport_focal_pixels(viewport_height, vertical_fov(projection));
    let elapsed_seconds = ring_motion_clock.elapsed_seconds();

    for ring_index in 0..presentation.rings.len() {
        let body_index = presentation.rings[ring_index].body_index;
        let domain_entity = presentation.rings[ring_index].domain_entity;
        let proxy_entity = presentation.rings[ring_index].proxy_entity;
        let wake_patch_proxy_entity = presentation.rings[ring_index].wake_patch_proxy_entity;
        let body_id = presentation.rings[ring_index].body_id;
        let material_handle = presentation.rings[ring_index].material.clone();
        let Some(body_link) = presentation.bodies.get(body_index) else {
            continue;
        };
        if body_link.body_id != body_id || body_link.domain_entity != domain_entity {
            continue;
        }
        let lighting_gain = body_link.lighting_gain;
        let body_material_handle = body_link.material.clone();
        let Ok(body) = body_records.get(domain_entity) else {
            continue;
        };
        let Some(profile) = generated_profile(body) else {
            continue;
        };
        let Some(display_position) = presentation.display_positions.get(body_index).copied() else {
            continue;
        };
        let Some(display_radius) = presentation.display_radii.get(body_index).copied() else {
            continue;
        };
        let Some(physical_position_m) = presentation.physical_positions_m.get(body_index).copied()
        else {
            continue;
        };
        if !display_radius.is_finite() || display_radius <= 0.0 {
            continue;
        }

        let inner_radius =
            (profile.inner_radius_m / body.radius_m * f64::from(display_radius)) as f32;
        let outer_radius =
            (profile.outer_radius_m / body.radius_m * f64::from(display_radius)) as f32;
        if !inner_radius.is_finite() || !outer_radius.is_finite() || outer_radius <= inner_radius {
            continue;
        }

        let spin_pole = DVec3::from_array(body.spin.pole_system);
        let ring_frame = DQuat::from_rotation_arc(DVec3::Z, spin_pole);
        let basis_u = (ring_frame * DVec3::X).as_vec3();
        let basis_v = (ring_frame * DVec3::Y).as_vec3();
        let basis_n = (ring_frame * DVec3::Z).as_vec3();
        let camera_relative = camera_position - display_position;
        let camera_ring_local = Vec3::new(
            camera_relative.dot(basis_u),
            camera_relative.dot(basis_v),
            camera_relative.dot(basis_n),
        );
        let rotation = Quat::from_xyzw(
            ring_frame.x as f32,
            ring_frame.y as f32,
            ring_frame.z as f32,
            ring_frame.w as f32,
        );

        let physical_per_display_unit =
            (body.radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32 / display_radius;
        let is_local_host_ring = presentation
            .minor_body_local_view
            .is_none_or(|view| body_id == view.host_id);
        let local_origin_m = presentation
            .minor_body_local_view
            .map_or(DVec3::ZERO, |view| view.origin_physical_m);
        let physical_center = ((physical_position_m - local_origin_m)
            / DisplayScale::METERS_PER_DISPLAY_UNIT)
            .as_vec3();
        let physical_offset = physical_center - display_position * physical_per_display_unit;
        let position_transform = Vec4::new(
            physical_per_display_unit,
            physical_offset.x,
            physical_offset.y,
            physical_offset.z,
        );

        let projected_width_px = projected_size_pixels(
            (outer_radius - inner_radius) as f64,
            display_position,
            camera_position,
            view_direction,
            focal_pixels,
        );
        let grain_scale = profile.grain_scale_radial_fraction
            * RING_GRAIN_SPACING_SCALE
            * RING_PARTICLE_DIAMETER_SCALE;
        let projected_grain_size_px = projected_width_px * grain_scale;
        let intermediate_lod = smoothstep01(
            (projected_width_px - INTERMEDIATE_START_PX)
                / (INTERMEDIATE_FULL_PX - INTERMEDIATE_START_PX),
        );
        let close_metrics = close_detail_metrics(
            camera_ring_local,
            inner_radius,
            outer_radius,
            display_radius,
            grain_scale,
            focal_pixels,
        );
        let close_lod = close_metrics.weight;
        // Nearest-patch telemetry mirrors the shader's local, distance-driven
        // tier selection; each fragment independently selects its active pair.
        let detail_tier_weights = close_metrics.detail_tier_weights;
        let detail_tier_size_px = close_metrics.detail_tier_size_px;
        let parent_particle_weight = detail_tier_weights[0];
        let child_particle_weight = detail_tier_weights[1];

        let phase_field = evaluate_ring_phases(profile, body.mass_kg, elapsed_seconds);
        let visible_radial_pixel_span = projected_width_px.min(viewport_diagonal_px.max(1.0));
        let parent_spacing_fraction = ((profile.outer_radius_m - profile.inner_radius_m)
            / profile.outer_radius_m) as f32
            * profile.grain_scale_radial_fraction
            * RING_GRAIN_SPACING_SCALE;
        let differential_shear_cells_per_pixel = phase_field.differential_phase_span_rad
            / visible_radial_pixel_span.max(1.0)
            / parent_spacing_fraction.max(0.0001);
        let screen_motion_visibility = 1.0
            - smoothstep01(
                (differential_shear_cells_per_pixel - SHEAR_DETAIL_START_CELLS_PER_PIXEL)
                    / (SHEAR_DETAIL_FULL_CELLS_PER_PIXEL - SHEAR_DETAIL_START_CELLS_PER_PIXEL),
            );
        let differential_motion_weight = phase_field
            .phase_table_quality
            .min(screen_motion_visibility);

        let lighting_uniform = ring_lighting_uniform(
            profile,
            body,
            physical_position_m,
            lighting_gain,
            &presentation,
            &body_records,
        );
        let mut uniform = RingDisplayUniform::from_profile(profile);
        uniform.closeup_particle.w = presentation.ring_wake_debug_mode.shader_value();
        let mut moon_wake_diagnostics =
            std::mem::take(&mut presentation.rings[ring_index].telemetry.moon_wakes);
        moon_wake_diagnostics.clear();
        let mut moon_wake_uniforms = [RingMoonWakeUniform::default(); RING_MOON_WAKE_SHADER_SLOTS];
        let mut moon_wake_patch_uniforms =
            [RingMoonWakePatchUniform::default(); RING_MOON_WAKE_PATCH_SLOTS];
        let selected_wake_count = evaluate_ring_wakes(
            &presentation.rings[ring_index].wake_body_indices,
            &mut moon_wake_uniforms,
            &mut moon_wake_patch_uniforms,
            &mut moon_wake_diagnostics,
            body_index,
            body,
            display_position,
            display_radius,
            ring_frame,
            camera_ring_local,
            camera_position,
            view_direction,
            focal_pixels,
            is_local_host_ring,
            &clock,
            &presentation,
            &body_records,
        );
        uniform.position_transform = position_transform;
        uniform.moon_wakes = moon_wake_uniforms;
        uniform.moon_wake_count = UVec4::new(selected_wake_count as u32, 0, 0, 0);
        let selected_patch_count = moon_wake_patch_uniforms
            .iter()
            .take(selected_wake_count * 2)
            .filter(|patch| patch.center_activity.z > INCLINED_WAKE_TUNING.minimum_patch_activity)
            .count();
        uniform.moon_wake_patches = moon_wake_patch_uniforms;
        uniform.moon_wake_patch_count = UVec4::new(selected_patch_count as u32, 0, 0, 0);
        uniform.lighting = lighting_uniform;
        uniform.detail.x *= RING_GRAIN_SPACING_SCALE;
        uniform.detail.z = intermediate_lod;
        uniform.lod = Vec4::new(
            1.0 - intermediate_lod,
            intermediate_lod * (1.0 - close_lod),
            intermediate_lod * close_lod,
            projected_width_px,
        );
        // Keep the annulus and close-particle field independent from the
        // resolved differential-motion weight. The close field retains rigid
        // reference-radius rotation when unresolved shear is filtered out.
        uniform.motion = Vec4::new(
            phase_field.phase_table_quality,
            screen_motion_visibility,
            phase_field.reference_phase_rad,
            lighting_gain,
        );
        uniform.basis_u = basis_u.extend(0.0);
        uniform.basis_v = basis_v.extend(0.0);
        uniform.basis_n = basis_n.extend(0.0);
        uniform.closeup_camera = camera_ring_local.extend(display_radius);
        uniform.phase_offsets = phase_field.phase_offsets;

        let view_plane_cosine = basis_n.dot(view_direction).abs();
        let star_plane_incidence = (0..MAX_STARS as usize)
            .map(|index| {
                let source = lighting_uniform.star_offsets[index].truncate();
                source.try_normalize().map_or(0.0, |direction| {
                    direction.dot(basis_n).abs() * lighting_uniform.star_weights[index]
                })
            })
            .sum::<f32>();

        if let Some(mut material) = ring_materials.get_mut(&material_handle) {
            material.extension.params = uniform;
        }
        if let Some(mut material) = solar_materials.get_mut(&body_material_handle) {
            material.extension.params.ring_lighting = lighting_uniform;
        }
        if let Ok((proxy, mut transform, mut visibility)) = ring_proxies.get_mut(proxy_entity) {
            debug_assert_eq!(proxy.body_id, body_id);
            *visibility = if is_local_host_ring {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            transform.translation = display_position;
            transform.rotation = rotation;
            transform.scale = Vec3::splat(outer_radius);
        }
        if let Ok((proxy, mut transform, mut visibility)) =
            ring_wake_patch_proxies.get_mut(wake_patch_proxy_entity)
        {
            debug_assert_eq!(proxy.body_id, body_id);
            let has_active_patch = moon_wake_patch_uniforms
                .iter()
                .take(selected_patch_count)
                .any(|patch| patch.center_activity.z > INCLINED_WAKE_TUNING.minimum_patch_activity);
            *visibility = if is_local_host_ring && has_active_patch {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            transform.translation = display_position;
            transform.rotation = rotation;
            transform.scale = Vec3::splat(outer_radius);
        }

        presentation.rings[ring_index].telemetry = RingPresentationTelemetry {
            display_inner_radius: inner_radius,
            display_outer_radius: outer_radius,
            lod_weights: [
                1.0 - intermediate_lod,
                intermediate_lod * (1.0 - close_lod),
                intermediate_lod * close_lod,
            ],
            projected_width_px,
            projected_grain_size_px,
            close_detail_weight: close_lod,
            close_particle_size_px: close_metrics.particle_size_px,
            close_patch_distance_display: close_metrics.nearest_distance_display,
            detail_tier_weights,
            detail_tier_size_px,
            parent_particle_weight,
            child_particle_weight,
            parent_particle_size_px: detail_tier_size_px[0],
            child_particle_size_px: detail_tier_size_px[1],
            procedural_particle_layer_active: close_lod > 0.001,
            view_plane_cosine,
            stellar_plane_incidence: star_plane_incidence,
            shadow_source_count: lighting_uniform.star_weights.w as u8,
            ringshine_gain: lighting_uniform.profile.w,
            motion_detail_visibility: differential_motion_weight,
            differential_phase_span_rad: phase_field.differential_phase_span_rad,
            differential_shear_cells_per_pixel,
            phase_table_quality: phase_field.phase_table_quality,
            screen_motion_visibility,
            differential_motion_weight,
            phase_inner_rad: phase_field.phase_summary_rad[0],
            phase_middle_rad: phase_field.phase_summary_rad[1],
            phase_outer_rad: phase_field.phase_summary_rad[2],
            moon_wakes: moon_wake_diagnostics,
        };
    }
}

#[derive(Clone, Copy)]
struct CloseDetailMetrics {
    weight: f32,
    particle_size_px: f32,
    nearest_distance_display: f32,
    detail_tier_weights: [f32; 5],
    detail_tier_size_px: [f32; 5],
}

fn close_detail_metrics(
    camera_local: Vec3,
    inner_radius: f32,
    outer_radius: f32,
    host_display_radius: f32,
    grain_scale: f32,
    focal_pixels: f32,
) -> CloseDetailMetrics {
    let grain_size_display = (outer_radius - inner_radius) * grain_scale;
    if !grain_size_display.is_finite() || grain_size_display <= 0.0 {
        return CloseDetailMetrics {
            weight: 0.0,
            particle_size_px: 0.0,
            nearest_distance_display: f32::INFINITY,
            detail_tier_weights: [0.0; 5],
            detail_tier_size_px: [0.0; 5],
        };
    }

    let camera_plane_radius = camera_local.truncate().length();
    let nearest_radius = camera_plane_radius.clamp(inner_radius, outer_radius);
    let nearest_direction = if camera_plane_radius > 1.0e-5 {
        camera_local.truncate() / camera_plane_radius
    } else {
        Vec2::X
    };
    let nearest_point = nearest_direction * nearest_radius;
    let offset_to_surface = Vec3::new(
        nearest_point.x - camera_local.x,
        nearest_point.y - camera_local.y,
        -camera_local.z,
    );
    let nearest_distance_display = offset_to_surface.length();
    // Keep pixel diameter as diagnostic data only. It does not gate the
    // visible representation or the local distance-driven detail tiers.
    let lod_depth = nearest_distance_display.max(host_display_radius * 0.08);
    let particle_size_px = grain_size_display * focal_pixels / lod_depth;
    let proximity_distance_host_radii = nearest_distance_display / host_display_radius;
    let proximity = 1.0
        - smoothstep01(
            (proximity_distance_host_radii - CLOSE_DETAIL_PROXIMITY_START_HOST_RADII)
                / (CLOSE_DETAIL_PROXIMITY_END_HOST_RADII - CLOSE_DETAIL_PROXIMITY_START_HOST_RADII),
        );
    let distance_in_parent_diameters = nearest_distance_display / grain_size_display;
    let tier_lod_weights = particle_detail_tier_lod_weights(distance_in_parent_diameters);
    let detail_tier_weights = tier_lod_weights.map(|tier_weight| tier_weight * proximity);
    let detail_tier_size_px =
        PARTICLE_DETAIL_TIER_SPACING_SCALES.map(|tier_scale| particle_size_px * tier_scale);

    CloseDetailMetrics {
        weight: proximity,
        particle_size_px,
        nearest_distance_display,
        detail_tier_weights,
        detail_tier_size_px,
    }
}

fn particle_detail_tier_lod_weights(distance_in_parent_diameters: f32) -> [f32; 5] {
    let mut lower_tier = 0;
    for candidate_tier in 1..PARTICLE_DETAIL_TIER_SPACING_SCALES.len() - 1 {
        if distance_in_parent_diameters
            < PARTICLE_DETAIL_SPLIT_START_DIAMETERS[candidate_tier]
                * PARTICLE_DETAIL_TIER_SPACING_SCALES[candidate_tier]
        {
            lower_tier = candidate_tier;
        }
    }

    let lower_tier_scale = PARTICLE_DETAIL_TIER_SPACING_SCALES[lower_tier];
    let distance_in_tier_diameters = distance_in_parent_diameters / lower_tier_scale;
    let nominal_split_weight = 1.0
        - smoothstep01(
            (distance_in_tier_diameters - PARTICLE_DETAIL_SPLIT_FULL_DIAMETERS[lower_tier])
                / (PARTICLE_DETAIL_SPLIT_START_DIAMETERS[lower_tier]
                    - PARTICLE_DETAIL_SPLIT_FULL_DIAMETERS[lower_tier]),
        );
    let split_weight = smoothstep01(
        (nominal_split_weight - PARTICLE_DETAIL_BLEND_WEIGHT_START)
            / (PARTICLE_DETAIL_BLEND_WEIGHT_END - PARTICLE_DETAIL_BLEND_WEIGHT_START),
    );
    let mut weights = [0.0; 5];
    weights[lower_tier] = 1.0 - split_weight;
    weights[lower_tier + 1] = split_weight;
    weights
}

fn generated_profile(body: &BodyRecord) -> Option<&RingSystemProfile> {
    match body.ring_generation.as_ref()? {
        RingGenerationOutcome::Generated { profile, .. } => Some(profile),
        RingGenerationOutcome::NoOccurrence { .. }
        | RingGenerationOutcome::NoStableRegion { .. } => None,
    }
}

fn viewport_focal_pixels(viewport_height: f32, vertical_fov: f32) -> f32 {
    if viewport_height <= 0.0 || !viewport_height.is_finite() || vertical_fov <= 0.0 {
        return 0.0;
    }
    viewport_height / (2.0 * (vertical_fov * 0.5).tan())
}

fn projected_size_pixels(
    display_size: f64,
    display_position: Vec3,
    camera_position: Vec3,
    view_direction: Vec3,
    focal_pixels: f32,
) -> f32 {
    let depth = (display_position - camera_position).dot(view_direction);
    if depth <= 0.0 || focal_pixels <= 0.0 {
        return 0.0;
    }
    (display_size as f32 * focal_pixels / depth).max(0.0)
}
