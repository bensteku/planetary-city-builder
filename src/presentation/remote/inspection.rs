use bevy::{
    ecs::system::In,
    prelude::{Transform, With, World},
    window::{PrimaryWindow, Window},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{
    DisplayScale,
    actions::{ACTION_SCHEMA_VERSION, ActionQueue},
    navigation::NavigationState,
    scene::{
        CloudWindSpeedMultiplier, HabitabilityOverlayState, MINOR_BODY_LOD_LEVEL_COUNT,
        MINOR_BODY_SHAPE_GENERATOR_VERSION, MINOR_BODY_SHAPE_TUNING, MinorBodyShapeMeshCache,
        PresentationState, RING_TIME_RATE_BLEND_END_MULTIPLIER,
        RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND, RegenerationDiagnostics, RingMotionClock,
        SystemCamera, UiOverlayState, evaluate_jet_phases, evaluate_storm_motion,
        central_object_presentation_input,
        minor_body_shape_axis_scales, minor_body_shape_feature_axis_body_local,
        minor_body_shape_morphology, ring_effective_time_rate, ring_presentation_time_multiplier,
        star_presentation_input,
    },
};
mod camera;
mod central_object;
mod coordinates;
mod habitability;
mod ring_presentation;
mod star;
mod star_activity;
use self::camera::{camera_state_json, scale_state_json};
use self::central_object::central_object_presentation_json;
use self::coordinates::{render_frame_json, system_display_position};
use self::habitability::habitability_inspection_json;
use self::star::star_presentation_json;
use self::star_activity::star_activity_inspection_json;
use super::{minor_body_render_mesh_diagnostic, navigation_mode_name, rejected};
use crate::universe::{
    BodyKind, BodyRecord, GeneratedSystemMetadata, HabitabilityScreenRuntime, OrbitalFrameRecord,
    STELLAR_REFERENCE_DATA_VERSION, SandboxClock,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectRequest {
    schema_version: u32,
}

pub(super) fn inspect_scene(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: InspectRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid inspect request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }

    let viewport = {
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.iter(world).next().map(|window| {
            let size = window.physical_size();
            [size.x, size.y]
        })
    };
    let camera_transform = {
        let mut cameras = world.query_filtered::<&Transform, With<SystemCamera>>();
        cameras.iter(world).next().copied()
    };
    let navigation = world.resource::<NavigationState>();
    let display_scale = world.resource::<DisplayScale>();
    let clock = world.resource::<SandboxClock>();
    let ring_motion_clock = world.resource::<RingMotionClock>();
    let effective_ring_time_rate = if clock.is_paused() {
        0.0
    } else {
        ring_effective_time_rate(clock.time_scale())
    };
    let cloud_wind_speed_multiplier = world.resource::<CloudWindSpeedMultiplier>();
    let queue = world.resource::<ActionQueue>();
    let ambient_light = world.resource::<bevy::prelude::GlobalAmbientLight>();
    let presentation = world.resource::<PresentationState>();
    let ui_overlays = world.resource::<UiOverlayState>();
    let habitability_overlay = world.resource::<HabitabilityOverlayState>();
    let minor_shape_cache = world.resource::<MinorBodyShapeMeshCache>();
    let metadata = world.resource::<GeneratedSystemMetadata>();
    let habitability_screen = world.resource::<HabitabilityScreenRuntime>();
    let regeneration = world.resource::<RegenerationDiagnostics>();
    let bodies: Vec<_> = presentation
        .bodies
        .iter()
        .enumerate()
        .filter_map(|(index, body)| {
            let record = world.get::<BodyRecord>(body.domain_entity)?;
            let star_input = star_presentation_input(metadata.seed, record);
            let star_presentation = star_presentation_json(star_input);
            let central_object_presentation = central_object_presentation_json(
                central_object_presentation_input(metadata.seed, record),
            );
            let star_visual_effects = body.star_atmosphere.as_ref().map(|effects| {
                let activity_json = star_input.map(|star| {
                    star_activity_inspection_json(star, clock.elapsed_seconds() / 86_400.0)
                });
                json!({
                    "corona_layer": true,
                    "corona_representation": "seeded activity-complex strands",
                    "active_region_model": "broad magnetic regions; only a seeded subset forms dark sunspot groups",
                    "chromosphere_layer": true,
                    "chromosphere_representation": "seeded offset sphere with active-site and limb emission",
                    "prominence_loop_count": effects.prominence_loop_count,
                    "jet_strand_count": effects.jet_strand_count,
                    "cool_filament_count": effects.filament_strand_count,
                    "filament_representation": "softened seeded boundary strands with disk absorption and off-limb emission",
                    "coronal_hole_representation": "irregular reduced-emission masks in the chromosphere layer",
                    "streamer_fan_count": effects.streamer_fan_count,
                    "streamer_representation": "seeded broad low-opacity coronal ribbons",
                    "eruption_layer": "analytic expansion of the first loop at the primary activity site",
                    "activity_complex": activity_json
                })
            });
            let parent_shadow_enabled = matches!(
                body.kind,
                BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
            )
                && body
                    .parent_index
                    .and_then(|parent_index| presentation.bodies.get(parent_index))
                    .is_some_and(|parent| {
                        matches!(parent.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
                    })
                && presentation
                    .bodies
                    .iter()
                    .any(|candidate| candidate.kind.is_system_center());
            let storm_motion = evaluate_storm_motion(
                &body.appearance,
                clock.elapsed_seconds(),
                *cloud_wind_speed_multiplier,
                record.radius_m,
            );
            let jet_phases = evaluate_jet_phases(
                &body.appearance,
                clock.elapsed_seconds(),
                *cloud_wind_speed_multiplier,
                record.radius_m,
            );
            let jet_lane_phases: Vec<_> = jet_phases
                .profiles
                .iter()
                .enumerate()
                .map(|(lane, profile)| {
                    json!({
                        "lane": lane,
                        "signed_rate": profile.x,
                        "bulk_phase_rad": profile.y,
                        "fine_phase_rad": profile.z
                    })
                })
                .collect();
            let storm_features_body_local: Vec<_> = body
                .appearance
                .features
                .iter()
                .take(body.appearance.storm_count)
                .enumerate()
                .map(|(storm_index, feature)| {
                    let profile = body.appearance.storm_profiles[storm_index];
                    let flow = body.appearance.storm_flow_profiles[storm_index];
                    let edge_offsets = body.appearance.storm_edge_offsets[storm_index];
                    let material_seeds = body.appearance.storm_material_seeds[storm_index];
                    let runtime_center = storm_motion.centers[storm_index];
                    let runtime_wind = storm_motion.winds[storm_index];
                    let runtime_phases = storm_motion.phases[storm_index];
                    let eddy_radius = 0.20 + 0.40 * material_seeds.w;
                    let eddy_angle = material_seeds.z;
                    let eddy_center = [
                        eddy_radius * eddy_angle.cos(),
                        eddy_radius * eddy_angle.sin(),
                    ];
                    let has_second_eddy = body.appearance.has_major_storm && storm_index == 0;
                    let second_eddy_radius = 0.58 - eddy_radius * 0.45;
                    let second_eddy_angle = eddy_angle + 2.35;
                    json!({
                        "unit_direction": [feature.x, feature.y, feature.z],
                        "current_unit_direction": [runtime_center.x, runtime_center.y, runtime_center.z],
                        "signed_drift_multiplier": runtime_center.w,
                        "signed_relative_wind_m_s": runtime_wind.x,
                        "exterior_deflection_strength": runtime_wind.y,
                        "downstream_sign": runtime_wind.z,
                        "core_phase_seed_rad": material_seeds.x,
                        "core_phase_rad": runtime_phases.x,
                        "collar_phase_seed_rad": material_seeds.y,
                        "collar_phase_rad": runtime_phases.y,
                        "interior_eddy_angle_seed_rad": material_seeds.z,
                        "interior_eddy_radius_seed": material_seeds.w,
                        "interior_eddy_centers_normalized": [
                            eddy_center,
                            if has_second_eddy {
                                [
                                    second_eddy_radius * second_eddy_angle.cos(),
                                    second_eddy_radius * second_eddy_angle.sin(),
                                ]
                            } else {
                                [0.0, 0.0]
                            }
                        ],
                        "interior_eddy_support_radii_normalized": [
                            0.22,
                            if has_second_eddy { 0.18 } else { 0.0 }
                        ],
                        "edge_phase_seed_rad": edge_offsets.w,
                        "edge_phase_rad": runtime_phases.z,
                        "edge_ripple_phase_offsets_rad": [edge_offsets.x, edge_offsets.y, edge_offsets.z],
                        "angular_radius_rad": feature.w,
                        "aspect_ratio": profile.x * profile.x,
                        "edge_softness": profile.y,
                        "edge_irregularity": profile.z,
                        "prominence": profile.w,
                        "signed_circulation_harmonic": flow.x,
                        "circulation_strength": flow.y,
                        "white_trail_strength": flow.z,
                        "white_core_strength": flow.w
                    })
                })
                .collect();
            let appearance = json!({
                "version": body.appearance.version,
                "seed": body.appearance.seed,
                "profile": body.appearance.profile,
                "base_color_srgb": body.appearance.base_color_srgb,
                "accent_color_srgb": body.appearance.accent_color_srgb,
                "storm_color_srgb": body.appearance.storm_color_srgb,
                "storm_colors_srgb": body.appearance.storm_colors_srgb,
                "has_major_storm": body.appearance.has_major_storm,
                "storm_features_body_local": storm_features_body_local,
                "band_palette_srgb": body.appearance.band_palette_srgb,
                "band_traits": body.appearance.band_traits,
                "jet_speed_multipliers": body.appearance.jet_speed_multipliers,
                "jet_lane_phases": jet_lane_phases,
                "cap_bulk_phase_rad": jet_phases.cap_bulk_phase,
                "cap_fine_phase_rad": jet_phases.cap_fine_phase,
                "irradiation_factor": body.appearance.irradiation_factor,
                "band_strength": body.appearance.band_strength,
                "band_count": body.appearance.band_count,
                "turbulence_strength": body.appearance.turbulence_strength,
                "storm_strength": body.appearance.storm_strength,
                "storm_count": body.appearance.storm_count,
                "cloud_relief_strength": body.appearance.cloud_relief_strength,
                "cloud_wind_speed_m_s": body.appearance.cloud_wind_speed_m_s,
                "cloud_wind_shear": body.appearance.cloud_wind_shear,
                "cloud_fine_turnover_multiplier": body.appearance.cloud_fine_turnover_multiplier,
                "brown_dwarf_cloud_sedimentation_efficiency": body.appearance.brown_dwarf_cloud_sedimentation_efficiency,
                "brown_dwarf_log_surface_gravity_cgs": body.appearance.brown_dwarf_log_surface_gravity_cgs,
                "brown_dwarf_emission_strength": body.appearance.brown_dwarf_emission_strength,
                "crater_strength": body.appearance.crater_strength,
                "crater_count": body.appearance.crater_count,
                "noise_strength": body.appearance.noise_strength,
                "temporary_relief_strength": body.appearance.relief_strength
            });
            let ring_presentation = presentation
                .rings
                .iter()
                .find(|ring| ring.body_id == body.body_id)
                .map(|ring| {
                    ring_presentation::to_json(
                        &ring.telemetry,
                        record,
                        effective_ring_time_rate,
                    )
                });
            let minor_body_shape_presentation = record.minor_body_shape.map(|descriptor| {
                json!({
                    "generator_version": descriptor.generator_version,
                    "morphology": minor_body_shape_morphology(descriptor),
                    "axis_scales": minor_body_shape_axis_scales(descriptor),
                    "feature_axis_body_local": minor_body_shape_feature_axis_body_local(descriptor),
                    "interaction_envelope": body.interaction_envelope.map(|envelope| json!({
                        "shape": "ellipsoid_of_revolution",
                        "equatorial_semiaxis_body_radii": envelope.equatorial_semiaxis,
                        "polar_semiaxis_body_radii": envelope.polar_semiaxis,
                        "spin_axis_body_local": [0.0, 0.0, 1.0]
                    })),
                    "shader_surface_kind": body.appearance.shader_kind,
                    "render_mesh": minor_body_render_mesh_diagnostic(
                        world,
                        body.proxy_entity,
                        descriptor,
                        minor_shape_cache,
                    ),
                    "lod_level_count": MINOR_BODY_LOD_LEVEL_COUNT,
                    "mesh_cached": minor_shape_cache.contains(descriptor),
                    "closeup_active": presentation.minor_body_closeup.is_some_and(|view| view.body_id == body.body_id)
                })
            });
            let bulk_density_kg_m3 = record.mass_kg
                / ((4.0 / 3.0) * std::f64::consts::PI * record.radius_m.powi(3));
            let render_local_position = presentation.display_positions.get(index).copied();
            let physical_position_m = presentation.physical_positions_m.get(index).copied();
            let system_display_position =
                system_display_position(presentation.system_display_positions.get(index).copied());
            Some(json!({
                "id": body.body_id,
                "parent_id": record.parent,
                "parent_frame_id": record.parent_frame,
                "kind": record.kind.as_str(),
                "display_position": system_display_position,
                "render_local_position": render_local_position.map(|position| position.to_array()),
                "physical_position_m": physical_position_m.map(|position| position.to_array()),
                "display_radius": presentation.display_radii.get(index),
                "local_orbit_display_scale": body.local_orbit_display_scale,
                "orbit_clearance_scale": body.orbit_clearance_scale,
                "mass_kg": record.mass_kg,
                "mass_is_override": record.mass_is_override,
                "radius_m": record.radius_m,
                "radius_is_override": record.radius_is_override,
                "surface_gravity_m_s2": record.surface_gravity_m_s2(),
                "luminosity_w": record.luminosity_w,
                "luminosity_is_override": record.luminosity_is_override,
                "star_presentation": star_presentation,
                "central_object_presentation": central_object_presentation,
                "star_visual_effects": star_visual_effects,
                "appearance": appearance,
                "presentation_illumination_gain": body.lighting_gain,
                "stellar_illumination_visibility": body.stellar_illumination_visibility,
                "stellar_camera_visibility": body.stellar_camera_visibility,
                "unresolved_body_marker": {
                    "projected_diameter_px": body.projected_diameter_px,
                    "reflected_pixel_flux_estimate": body.reflected_pixel_flux_estimate,
                    "conservative_upper_bound_pixel_flux_estimate": body.conservative_upper_bound_pixel_flux_estimate,
                    "evaluation_status": body.unresolved_marker_evaluation_status.as_str(),
                    "detailed_star_evaluations": body.detailed_star_evaluations,
                    "opacity": body.unresolved_marker_alpha
                },
                "stellar_point_cue": {
                    "weight": body.stellar_point_cue_weight,
                    "linear_intensity": body.stellar_point_cue_linear_intensity,
                    "mesh_emission_weight": body.stellar_mesh_emission_weight
                },
                "parent_shadow_enabled": parent_shadow_enabled,
                "spin": record.spin,
                "spin_orientation_system_xyzw": record.spin.orientation_at_seconds(clock.elapsed_seconds()).map(|rotation| [rotation.x, rotation.y, rotation.z, rotation.w]),
                "spin_is_override": record.spin_is_override,
                "orbit": record.orbit,
                "orbit_is_override": record.orbit_is_override,
                "minor_body_shape": record.minor_body_shape,
                "minor_moon_properties": record.minor_moon_properties,
                "minor_body_shape_presentation": minor_body_shape_presentation,
                "bulk_density_kg_m3": bulk_density_kg_m3,
                "ring_generation": record.ring_generation,
                "major_moon_population": record.major_moon_population,
                "ring_presentation": ring_presentation,
            }))
        })
        .collect();
    let frames: Vec<_> = presentation
        .frames
        .iter()
        .enumerate()
        .filter_map(|(index, frame)| {
            let record = world.get::<OrbitalFrameRecord>(frame.domain_entity)?;
            let physical_position_m = presentation.frame_physical_positions_m.get(index).copied();
            let render_local_position = presentation.frame_display_positions.get(index).copied();
            let system_display_position = system_display_position(
                presentation
                    .frame_system_display_positions
                    .get(index)
                    .copied(),
            );
            Some(json!({
                "id": record.id,
                "parent_frame_id": record.parent_frame,
                "mass_kg": record.mass_kg,
                "relative_orbit": record.relative_orbit,
                "relative_orbit_is_override": record.relative_orbit_is_override,
                "orbit": record.orbit,
                "orbit_is_override": record.orbit_is_override,
                "display_position": system_display_position,
                "render_local_position": render_local_position.map(|position| position.to_array()),
                "physical_position_m": physical_position_m.map(|position| position.to_array()),
                "orbit_clearance_scale": frame.orbit_clearance_scale,
            }))
        })
        .collect();

    let minor_body_closeup = presentation.minor_body_closeup;
    let minor_context_body_ids: Vec<_> = minor_body_closeup.map_or_else(Vec::new, |view| {
        let host_index = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == view.host_id);
        presentation
            .bodies
            .iter()
            .filter(|body| {
                body.kind.is_system_center()
                    || body.body_id == view.body_id
                    || body.body_id == view.host_id
                    || body.parent_index == host_index
            })
            .map(|body| body.body_id)
            .collect()
    });
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "navigation": {
            "mode": navigation_mode_name(navigation.mode),
            "selected_body_id": navigation.selected_body,
            "camera": camera_state_json(navigation, camera_transform),
            "render_frame": render_frame_json(presentation),
            "viewport_physical_px": viewport
        },
        "scale": scale_state_json(*display_scale),
        "minor_body_closeup": {
            "active": minor_body_closeup.is_some(),
            "selected_body_id": minor_body_closeup.map(|view| view.body_id),
            "host_body_id": minor_body_closeup.map(|view| view.host_id),
            "origin_physical_m": minor_body_closeup.map(|_| {
                presentation.render_frame.origin_physical_m.to_array()
            }),
            "meters_per_display_unit": crate::presentation::DisplayScale::METERS_PER_DISPLAY_UNIT,
            "physical_scale_blend": display_scale.blend(),
            "context_body_ids": minor_context_body_ids,
            "mesh_cache_entries": minor_shape_cache.entry_count(),
            "mesh_cache_capacity": minor_shape_cache.capacity(),
            "mesh_lod_level_count": MINOR_BODY_LOD_LEVEL_COUNT
        },
        "minor_body_shape_generation": {
            "generator_version": MINOR_BODY_SHAPE_GENERATOR_VERSION,
            "supported_versions": [MINOR_BODY_SHAPE_GENERATOR_VERSION],
            "morphology_families": ["triaxial", "bilobate", "impact-sculpted", "faceted", "equatorial-ridge"],
            "family_weights": MINOR_BODY_SHAPE_TUNING.family_weights,
            "lod_level_count": MINOR_BODY_LOD_LEVEL_COUNT,
            "axis_scale_range": MINOR_BODY_SHAPE_TUNING.axis_scale_range,
            "noise_frequencies": MINOR_BODY_SHAPE_TUNING.noise_frequencies,
            "noise_amplitudes": MINOR_BODY_SHAPE_TUNING.noise_amplitudes,
            "radial_bounds": MINOR_BODY_SHAPE_TUNING.radial_bounds,
            "lobe_strength_range": MINOR_BODY_SHAPE_TUNING.lobe_strength_range,
            "dent_depth_range": MINOR_BODY_SHAPE_TUNING.dent_depth_range,
            "dent_angular_radius_rad_range": MINOR_BODY_SHAPE_TUNING.dent_angular_radius_rad_range,
            "ridge_height_range": MINOR_BODY_SHAPE_TUNING.ridge_height_range,
            "ridge_width_rad_range": MINOR_BODY_SHAPE_TUNING.ridge_width_rad_range,
            "facet_plane_count": MINOR_BODY_SHAPE_TUNING.facet_plane_count,
            "facet_plane_offset_range": MINOR_BODY_SHAPE_TUNING.facet_plane_offset_range
        },
        "clock": {
            "elapsed_seconds": clock.elapsed_seconds(),
            "time_scale": clock.time_scale(),
            "paused": clock.is_paused(),
            "ring_presentation": {
                "elapsed_seconds": ring_motion_clock.elapsed_seconds(),
                "effective_rate_sim_seconds_per_real_second": if clock.is_paused() { 0.0 } else { ring_effective_time_rate(clock.time_scale()) },
                "nominal_effective_rate_sim_seconds_per_real_second": ring_effective_time_rate(clock.time_scale()),
                "presentation_multiplier": ring_presentation_time_multiplier(clock.time_scale()),
                "rate_cap_sim_seconds_per_real_second": RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND,
                "blend_end_time_scale_sim_seconds_per_real_second": RING_TIME_RATE_CAP_SIM_SECONDS_PER_REAL_SECOND * RING_TIME_RATE_BLEND_END_MULTIPLIER
            }
        },
        "presentation": {
            "cloud_wind_speed_multiplier": cloud_wind_speed_multiplier.multiplier()
        },
        "ambient_light": {
            "color_srgb": [
                ambient_light.color.to_srgba().red,
                ambient_light.color.to_srgba().green,
                ambient_light.color.to_srgba().blue
            ],
            "brightness": ambient_light.brightness
        },
        "commands": {"pending": queue.pending_count()},
        "ui_overlays_visible": ui_overlays.visible,
        "habitability": habitability_inspection_json(habitability_screen, habitability_overlay),
        "system": {
            "id": metadata.id,
            "seed": metadata.seed,
            "generator_version": metadata.generator_version,
            "generation_config": metadata.config,
            "effective_generation_config": metadata.resolved_config,
            "stellar_population": metadata.resolved_config.stellar_population,
            "stellar_reference_data_version": STELLAR_REFERENCE_DATA_VERSION,
            "habitability_screen_freshness": habitability_screen.freshness().as_str(),
            "habitability_screen_error": habitability_screen.failure(),
        },
        "regeneration_diagnostics": {
            "generation_ms": regeneration.generation_ms,
            "replacement_ms": regeneration.replacement_ms,
            "previous_body_count": regeneration.previous_body_count,
            "current_body_count": regeneration.current_body_count,
            "previous_frame_count": regeneration.previous_frame_count,
            "current_frame_count": regeneration.current_frame_count,
            "reclaimed_material_count": regeneration.reclaimed_material_count
        },
        "orbital_frames": frames,
        "bodies": bodies
    }))
}
