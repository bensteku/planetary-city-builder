use super::{
    appearance::{
        CloudWindSpeedMultiplier, GAS_FINE_CLOUD_ADVECTION_FACTOR, GAS_FINE_CLOUD_TURNOVER_RATE,
        GAS_TEMPORAL_FILTER_STRENGTH, JetPhaseUniforms, SolarMappedMaterial,
        StarAtmosphereMaterial, StarSurfaceMaterial, StarSurfaceUniform, StormMotionUniforms,
        evaluate_jet_phases, evaluate_storm_motion, star_presentation_input,
        update_star_atmosphere_material,
    },
    camera_aim::camera_transform,
    geometry::{
        MINOR_BODY_LOD_LEVEL_COUNT, MinorBodyShapeMeshCache, smoothstep01,
        sphere_lod_for_projected_diameter,
    },
    navigation::vertical_fov,
    parent_shadow::parent_shadow_uniform,
    state::{
        MutableBodyRenderProxies, PresentationState, PrimaryWindowSingle, SceneCameraSingle,
        SharedSphereMeshes,
    },
    unresolved_visibility::evaluate_unresolved_marker,
};
use crate::presentation::{DisplayScale, navigation::NavigationState};
use crate::universe::{BodyKind, BodyRecord, GeneratedSystemMetadata, SandboxClock};
use bevy::prelude::*;

const SIMULATION_SECONDS_PER_DAY: f64 = 86_400.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_body_proxies(
    time: Res<Time<Real>>,
    clock: Res<SandboxClock>,
    cloud_wind_speed_multiplier: Res<CloudWindSpeedMultiplier>,
    navigation: Res<NavigationState>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    sphere_meshes: Res<SharedSphereMeshes>,
    minor_body_mesh_cache: Res<MinorBodyShapeMeshCache>,
    mut presentation: ResMut<PresentationState>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    mut star_materials: ResMut<Assets<StarSurfaceMaterial>>,
    mut star_atmosphere_materials: ResMut<Assets<StarAtmosphereMaterial>>,
    metadata: Res<GeneratedSystemMetadata>,
    body_records: Query<&BodyRecord>,
    mut render_proxies: MutableBodyRenderProxies,
) {
    let (camera, _, projection) = *camera;
    let viewport_height = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()))
        .y as f32;
    let vertical_fov_rad = vertical_fov(projection);
    let active_camera_transform = camera_transform(&navigation, &presentation);
    let camera_position = active_camera_transform.translation;
    let view_direction = active_camera_transform.forward().as_vec3();
    let simulated_frame_delta_seconds = if clock.is_paused() {
        0.0
    } else {
        (clock.time_scale() * time.delta_secs_f64()).max(0.0)
    };
    for index in 0..presentation.bodies.len() {
        let body_link = &presentation.bodies[index];
        let body_id = body_link.body_id;
        let proxy_entity = body_link.proxy_entity;
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let display_position = presentation.display_positions[index];
        let physical_position_m = presentation.physical_positions_m[index];
        let display_radius = presentation.display_radii[index];
        let local_origin_m = presentation
            .minor_body_local_view
            .map_or(bevy::math::DVec3::ZERO, |view| view.origin_physical_m);
        let physical_center = ((physical_position_m - local_origin_m)
            / DisplayScale::METERS_PER_DISPLAY_UNIT)
            .as_vec3();
        let physical_radius = (body.radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32;
        // Dimensionless mapping from system display units to physical display units.
        let physical_per_display_unit = physical_radius / display_radius;
        let physical_offset = physical_center - display_position * physical_per_display_unit;
        let position_transform = Vec4::new(
            physical_per_display_unit,
            physical_offset.x,
            physical_offset.y,
            physical_offset.z,
        );
        let parent_shadow = parent_shadow_uniform(
            body_link.kind,
            body_link.parent_index,
            &presentation,
            &body_records,
        );
        let orientation = if body_link.kind == BodyKind::Star {
            // Temporarily keep stars fixed while reviewing the surface and loop shaders.
            // Re-enable stellar spin by restoring the query below:
            // body.spin.orientation_at_seconds(clock.elapsed_seconds())
            //     .unwrap_or(bevy::math::DQuat::IDENTITY)
            bevy::math::DQuat::IDENTITY
        } else {
            body.spin
                .orientation_at_seconds(clock.elapsed_seconds())
                .unwrap_or(bevy::math::DQuat::IDENTITY)
        };
        let camera_depth = (display_position - camera_position).dot(view_direction);
        let projected_diameter_px = if camera_depth > 0.0 && viewport_height > 0.0 {
            (2.0 * (display_radius / camera_depth).atan() / vertical_fov_rad * viewport_height)
                .max(0.0)
        } else {
            0.0
        };
        let unresolved_marker = evaluate_unresolved_marker(
            index,
            projected_diameter_px,
            camera_position,
            &presentation,
            &body_records,
        );
        let (requested_lod_index, requested_morph) =
            sphere_lod_for_projected_diameter(projected_diameter_px);
        let custom_shape_meshes = body
            .minor_body_shape
            .and_then(|descriptor| minor_body_mesh_cache.get(descriptor));
        let (mesh_lod_index, mesh_morph, mesh_handle) = if let Some(levels) = custom_shape_meshes {
            let mesh_lod_index = requested_lod_index.min(MINOR_BODY_LOD_LEVEL_COUNT - 1);
            let mesh_morph = if mesh_lod_index == MINOR_BODY_LOD_LEVEL_COUNT - 1 {
                1.0
            } else {
                requested_morph
            };
            (mesh_lod_index, mesh_morph, levels[mesh_lod_index].clone())
        } else {
            (
                requested_lod_index,
                requested_morph,
                sphere_meshes.levels[requested_lod_index].clone(),
            )
        };
        let close_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_diameter_px - 180.0) / (520.0 - 180.0))
        } else {
            0.0
        };
        let ultra_close_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_diameter_px - 900.0) / (2_200.0 - 900.0))
        } else {
            0.0
        };
        let projected_view_fraction = projected_diameter_px / viewport_height.max(1.0);
        let relief_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_view_fraction - 1.2) / (1.8 - 1.2))
        } else {
            0.0
        };
        let star_close_detail = if body_link.kind == BodyKind::Star {
            smoothstep01((projected_diameter_px - 180.0) / (480.0 - 180.0))
        } else {
            0.0
        };
        let star_ultra_close_detail = if body_link.kind == BodyKind::Star {
            smoothstep01((projected_diameter_px - 360.0) / (820.0 - 360.0))
        } else {
            0.0
        };
        let jet_phases = if body_link.kind == BodyKind::GasGiant {
            evaluate_jet_phases(
                &body_link.appearance,
                clock.elapsed_seconds(),
                *cloud_wind_speed_multiplier,
                body.radius_m,
            )
        } else {
            JetPhaseUniforms::default()
        };
        let wind_rate =
            f64::from(body_link.appearance.cloud_wind_speed_m_s) / body.radius_m.max(1.0);
        let wind_multiplier = cloud_wind_speed_multiplier.multiplier();
        let coarse_cloud_step = wind_rate * wind_multiplier * simulated_frame_delta_seconds;
        let fine_cloud_step = wind_rate
            * GAS_FINE_CLOUD_ADVECTION_FACTOR
            * (wind_multiplier
                * GAS_FINE_CLOUD_TURNOVER_RATE
                * f64::from(body_link.appearance.cloud_fine_turnover_multiplier)
                - wind_multiplier)
            * simulated_frame_delta_seconds;
        let gas_motion = Vec4::new(
            coarse_cloud_step.clamp(0.0, 1.0e12) as f32,
            fine_cloud_step.abs().clamp(0.0, 1.0e12) as f32,
            GAS_TEMPORAL_FILTER_STRENGTH,
            0.0,
        );
        let gas_flow = Vec4::new(
            jet_phases.cap_bulk_phase,
            body_link.appearance.cloud_wind_shear,
            body_link.appearance.cloud_wind_speed_m_s,
            jet_phases.cap_fine_phase,
        );
        let storm_motion = if body_link.kind == BodyKind::GasGiant {
            evaluate_storm_motion(
                &body_link.appearance,
                clock.elapsed_seconds(),
                *cloud_wind_speed_multiplier,
                body.radius_m,
            )
        } else {
            StormMotionUniforms::default()
        };
        let lod = Vec4::new(mesh_morph, close_detail, relief_detail, ultra_close_detail);
        if let Some(material_handle) = &body_link.material
            && materials.get(material_handle).is_some_and(|material| {
                let params = &material.extension.params;
                params.position_transform != position_transform
                    || params.illumination.x != body_link.lighting_gain
                    || params.parent_shadow != parent_shadow
                    || params.gas_flow != gas_flow
                    || params.gas_motion != gas_motion
                    || params.jet_speed_profiles != jet_phases.profiles
                    || params.storm_runtime_centers != storm_motion.centers
                    || params.storm_runtime_winds != storm_motion.winds
                    || params.storm_runtime_phases != storm_motion.phases
                    || params.lod != lod
            })
            && let Some(mut material) = materials.get_mut(material_handle)
        {
            let params = &mut material.extension.params;
            params.position_transform = position_transform;
            params.illumination.x = body_link.lighting_gain;
            params.parent_shadow = parent_shadow;
            params.gas_flow = gas_flow;
            params.gas_motion = gas_motion;
            params.jet_speed_profiles = jet_phases.profiles;
            params.storm_runtime_centers = storm_motion.centers;
            params.storm_runtime_winds = storm_motion.winds;
            params.storm_runtime_phases = storm_motion.phases;
            params.lod = lod;
        }

        if let Some(material_handle) = &body_link.star_surface_material
            && let Some(input) = star_presentation_input(metadata.seed, body)
            && let Some(mut material) = star_materials.get_mut(material_handle)
        {
            let params = &mut material.extension.params;
            let identity = UVec4::new(
                input.appearance_seed as u32,
                (input.appearance_seed >> 32) as u32,
                0,
                0,
            );
            let temperature_color = Color::srgb(
                input.blackbody_color_srgb[0],
                input.blackbody_color_srgb[1],
                input.blackbody_color_srgb[2],
            )
            .to_linear();
            let color = Vec4::new(
                temperature_color.red,
                temperature_color.green,
                temperature_color.blue,
                1.0,
            );
            if params.identity != identity || params.color != color {
                let current_lod = params.lod;
                *params = StarSurfaceUniform::from_input(input);
                params.lod = current_lod;
            }
            // Surface and hull phases follow elapsed simulation days at every time scale.
            let elapsed_days = clock.elapsed_seconds() / SIMULATION_SECONDS_PER_DAY;
            params.animation = params.animation_for_elapsed_days(elapsed_days);
            params.surface.z = StarSurfaceUniform::hull_phase_for_elapsed_days(elapsed_days);
            params.update_activity_for_elapsed_days(input, elapsed_days);
            params.update_active_region_phases(elapsed_days);
            params.lod = Vec4::new(mesh_morph, star_close_detail, star_ultra_close_detail, 0.0);
        }
        if let Some(effects) = &body_link.star_atmosphere
            && let Some(input) = star_presentation_input(metadata.seed, body)
        {
            let elapsed_days = clock.elapsed_seconds() / SIMULATION_SECONDS_PER_DAY;
            update_star_atmosphere_material(
                &mut star_atmosphere_materials,
                &effects.strand_material,
                input,
                elapsed_days,
                projected_diameter_px,
            );
            update_star_atmosphere_material(
                &mut star_atmosphere_materials,
                &effects.chromosphere_material,
                input,
                elapsed_days,
                projected_diameter_px,
            );
            update_star_atmosphere_material(
                &mut star_atmosphere_materials,
                &effects.filament_material,
                input,
                elapsed_days,
                projected_diameter_px,
            );
            update_star_atmosphere_material(
                &mut star_atmosphere_materials,
                &effects.corona_material,
                input,
                elapsed_days,
                projected_diameter_px,
            );
        }
        if let Ok((mut proxy, mut transform, mut mesh, mut visibility)) =
            render_proxies.get_mut(proxy_entity)
        {
            debug_assert_eq!(proxy.body_id, body_id);
            *visibility = Visibility::Visible;
            if proxy.mesh_lod_index != mesh_lod_index || mesh.0 != mesh_handle {
                mesh.0 = mesh_handle;
                proxy.mesh_lod_index = mesh_lod_index;
            }
            transform.translation = display_position;
            transform.scale = Vec3::splat(display_radius);
            transform.rotation = Quat::from_xyzw(
                orientation.x as f32,
                orientation.y as f32,
                orientation.z as f32,
                orientation.w as f32,
            );
        }
        presentation.bodies[index].projected_diameter_px = projected_diameter_px;
        presentation.bodies[index].reflected_pixel_flux_estimate =
            unresolved_marker.reflected_pixel_flux_estimate;
        presentation.bodies[index].unresolved_marker_alpha = unresolved_marker.marker_alpha;
    }
}
