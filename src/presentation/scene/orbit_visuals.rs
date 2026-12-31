use super::{
    appearance::{
        STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS, central_object_presentation_input,
        solar_luminous_power_lm,
    },
    black_hole_lensing::BlackHoleLensingSettings,
    geometry::{adaptive_orbit_path_points, localize_orbit_path_point, orbit_color},
    gizmo_overlay::{SystemOccludedGizmoConfig, TransitionOrbitGizmoConfig},
    interstellar_view::InterstellarViewState,
    ring_aware_orbits::{
        MoonOrbitMapping, map_moon_orbit_offset, moon_orbit_mapping, scale_orbital_offset,
    },
    state::{
        PresentationState, PrimaryWindowSingle, SceneCameraSingle, StarLight, SystemCamera,
        UiOverlayState,
    },
};
use crate::presentation::{
    DisplayScale, ScaleMode,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::GeneratedSystemMetadata;
use crate::universe::{
    BodyKind, BodyRecord, OrbitalFrameRecord, OrbitalPosition, RingGenerationOutcome,
};
use bevy::math::DVec3;
use bevy::prelude::*;

/// Dimensionless expansion from the farthest receiver surface in system display units to the
/// light cutoff radius in the same display-unit domain.
const STAR_LIGHT_RANGE_MARGIN_MULTIPLIER: f64 = 1.05;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_orbit_visuals(
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    presentation: Res<PresentationState>,
    ui_overlays: Res<UiOverlayState>,
    view_state: Res<InterstellarViewState>,
    metadata: Res<GeneratedSystemMetadata>,
    body_records: Query<&BodyRecord>,
    frame_records: Query<&OrbitalFrameRecord>,
    mut star_lights: Query<(&StarLight, &mut Transform, &mut PointLight)>,
    lensing_settings: Single<&BlackHoleLensingSettings, With<SystemCamera>>,
    mut gizmos: Gizmos<SystemOccludedGizmoConfig>,
    mut transition_gizmos: Gizmos<TransitionOrbitGizmoConfig>,
    mut orbit_points: Local<Vec<Vec3>>,
    mut compensated_orbit_points: Local<Vec<Vec3>>,
) {
    if view_state.is_interstellar() {
        return;
    }
    let (camera, _, _) = *camera;
    let camera_transform = presentation.render_frame.camera_local_transform;
    let viewport_size = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let clip_from_world = camera.clip_from_view()
        * Mat4::from(GlobalTransform::from(camera_transform).affine().inverse());
    let transition_orbits_active = view_state.source_blend_progress().is_some();
    let lensing = if transition_orbits_active {
        BlackHoleLensingSettings::default()
    } else {
        **lensing_settings
    };
    let focused_body_id = matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    )
    .then_some(navigation.selected_body)
    .flatten();
    let focused_body = focused_body_id.and_then(|focused_id| {
        presentation
            .bodies
            .iter()
            .find(|candidate| candidate.body_id == focused_id)
    });
    let minor_zoom_active = focused_body.is_some_and(|focused| focused.kind == BodyKind::MinorMoon);
    let focused_major_moon_host_id = focused_body
        .filter(|focused| matches!(focused.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .and_then(|focused| focused.parent_index)
        .and_then(|parent_index| presentation.bodies.get(parent_index))
        .map(|parent| parent.body_id);
    let focused_major_moon_orbit_scale = focused_body
        .filter(|focused| matches!(focused.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .map(|focused| focused.presentation_orbit_scale_factor)
        .filter(|scale| scale.is_finite() && *scale > 0.0);
    let visible_body_count = if ui_overlays.mode.shows_orbit_indicators() {
        presentation.bodies.len()
    } else {
        0
    };
    for index in 0..visible_body_count {
        let body_link = &presentation.bodies[index];
        if body_link.kind == BodyKind::MinorMoon && !ui_overlays.mode.shows_minor_moon_orbits() {
            continue;
        }
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(orbit) = body.orbit else {
            continue;
        };
        let orbit_reveal = view_state.orbit_indicator_reveal_weight(
            body_link.body_id,
            body_link.kind,
            presentation.orbit_bounds[index],
            presentation.system_pan_radius,
        );
        if orbit_reveal <= f32::EPSILON {
            continue;
        }
        let is_moon = matches!(
            body.kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        );
        let preserves_focused_moon_context = display_scale.mode() == ScaleMode::Adaptive
            && is_moon
            && (focused_body_id == Some(body_link.body_id)
                || focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id))
                || (body.kind == BodyKind::MinorMoon && body.parent == focused_major_moon_host_id));
        let body_orbit_blend = if preserves_focused_moon_context && !minor_zoom_active {
            0.0
        } else {
            display_scale.blend()
        };
        let presentation_radius = body_link.presentation_radius;
        let (orbit_mapping, parent_system_display_position, mapping_kind, orbit_parent_body) =
            if let Some(parent_index) = body_link.parent_index {
                let parent_link = &presentation.bodies[parent_index];
                let parent_display_radius = presentation.display_radii[parent_index];
                let parent_body = body_records.get(parent_link.domain_entity).ok();
                let parent_system_display_position =
                    presentation.system_display_positions[parent_index];
                let mapping = if is_moon && let Some(parent_body) = parent_body {
                    moon_orbit_mapping(
                        &display_scale,
                        body,
                        parent_body,
                        parent_link.presentation_radius,
                        parent_display_radius,
                        presentation_radius,
                        body_orbit_blend,
                    )
                } else {
                    MoonOrbitMapping {
                        parent_display_radius: parent_link.presentation_radius,
                        orbit_display_scale: 1.0,
                    }
                };
                (
                    mapping,
                    parent_system_display_position,
                    body_link.kind,
                    parent_body,
                )
            } else if let Some(parent_frame_index) = body_link.parent_frame_index {
                let parent_system_display_position =
                    presentation.frame_system_display_positions[parent_frame_index];
                (
                    MoonOrbitMapping {
                        parent_display_radius: 0.0,
                        orbit_display_scale: 1.0,
                    },
                    parent_system_display_position,
                    if body.kind.is_system_center() {
                        BodyKind::RockyPlanet
                    } else {
                        body_link.kind
                    },
                    None,
                )
            } else {
                (
                    MoonOrbitMapping {
                        parent_display_radius: 0.0,
                        orbit_display_scale: 1.0,
                    },
                    DVec3::ZERO,
                    body_link.kind,
                    None,
                )
            };
        // Dimensionless multiplier on display-space path offsets, never physical meters.
        let context_spacing_scale = if is_moon {
            1.0
        } else {
            display_scale.adaptive_context_spacing_scale()
        };
        let map_offset = |physical_offset: OrbitalPosition| {
            if presentation.render_frame.physical_mapping_active
                && presentation.minor_body_closeup.is_some()
                && body.kind == BodyKind::MinorMoon
                && orbit_parent_body.is_some_and(|parent| {
                    matches!(
                        parent.ring_generation.as_ref(),
                        Some(RingGenerationOutcome::Generated { .. })
                    )
                })
            {
                return scale_orbital_offset(
                    physical_offset,
                    DisplayScale::PHYSICAL_RADIUS_MULTIPLIER,
                );
            }
            if display_scale.mode() != ScaleMode::Presentation
                && body.kind == BodyKind::MinorMoon
                && body.parent == focused_major_moon_host_id
                && let Some(scale) = focused_major_moon_orbit_scale
            {
                return scale_orbital_offset(physical_offset, scale);
            }
            if let Some(parent_body) = orbit_parent_body {
                map_moon_orbit_offset(
                    &display_scale,
                    physical_offset,
                    body,
                    parent_body,
                    presentation_radius,
                    body_orbit_blend,
                    orbit_mapping,
                ) * body_link.orbit_clearance_scale
            } else {
                display_scale.map_orbital_offset_blended(
                    physical_offset,
                    mapping_kind,
                    orbit_mapping.parent_display_radius,
                    presentation_radius,
                    body_orbit_blend,
                ) * orbit_mapping.orbit_display_scale
                    * body_link.orbit_clearance_scale
            }
        };
        adaptive_orbit_path_points(
            orbit,
            map_offset,
            clip_from_world,
            viewport_size,
            |point| {
                localize_orbit_path_point(
                    parent_system_display_position,
                    point,
                    context_spacing_scale,
                    presentation.render_frame.origin_display,
                )
            },
            &mut orbit_points,
        );
        let color = with_reveal_opacity(orbit_color(body_link.kind), orbit_reveal);
        if transition_orbits_active {
            transition_gizmos.linestrip(orbit_points.iter().copied(), color);
        } else {
            prewarp_orbit_points(
                &orbit_points,
                &mut compensated_orbit_points,
                clip_from_world,
                lensing,
            );
            gizmos.linestrip(compensated_orbit_points.iter().copied(), color);
        }
    }

    let visible_frame_count = if ui_overlays.mode.shows_orbit_indicators() {
        presentation.frames.len()
    } else {
        0
    };
    for index in 0..visible_frame_count {
        let frame_link = &presentation.frames[index];
        let Ok(frame) = frame_records.get(frame_link.domain_entity) else {
            continue;
        };
        if frame.relative_orbit.is_none() {
            continue;
        }
        let (Some(parent_index), Some(orbit)) = (frame_link.parent_frame_index, frame.orbit) else {
            continue;
        };
        let frame_reveal = view_state.frame_orbit_indicator_reveal_weight(
            presentation.frame_orbit_bounds[index],
            presentation.system_pan_radius,
        );
        if frame_reveal <= f32::EPSILON {
            continue;
        }
        let parent_system_display_position =
            presentation.frame_system_display_positions[parent_index];
        let orbit_clearance_scale = frame_link.orbit_clearance_scale;
        let context_spacing_scale = display_scale.adaptive_context_spacing_scale();
        adaptive_orbit_path_points(
            orbit,
            |physical_offset| {
                display_scale.map_orbital_offset_blended(
                    physical_offset,
                    BodyKind::RockyPlanet,
                    0.0,
                    0.0,
                    display_scale.blend(),
                ) * orbit_clearance_scale
            },
            clip_from_world,
            viewport_size,
            |point| {
                localize_orbit_path_point(
                    parent_system_display_position,
                    point,
                    context_spacing_scale,
                    presentation.render_frame.origin_display,
                )
            },
            &mut orbit_points,
        );
        let color = with_reveal_opacity(orbit_color(BodyKind::Star), frame_reveal);
        if transition_orbits_active {
            transition_gizmos.linestrip(orbit_points.iter().copied(), color);
        } else {
            prewarp_orbit_points(
                &orbit_points,
                &mut compensated_orbit_points,
                clip_from_world,
                lensing,
            );
            gizmos.linestrip(compensated_orbit_points.iter().copied(), color);
        }
    }

    for (star_light, mut transform, mut light) in &mut star_lights {
        let Some(body_index) = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == star_light.body_id)
        else {
            continue;
        };
        transform.translation = presentation.display_positions[body_index];
        if let Some(&star_system_position) = presentation.system_display_positions.get(body_index) {
            light.range = star_light_range_display_units(star_system_position, &presentation);
        }
        if let Some(record) = presentation
            .bodies
            .get(body_index)
            .and_then(|body| body_records.get(body.domain_entity).ok())
        {
            let light_inputs = if record.kind == BodyKind::Star {
                super::appearance::star_presentation_input(metadata.seed, record)
                    .map(|star| (star.luminosity_w, star.scene_light_color()))
            } else {
                central_object_presentation_input(metadata.seed, record).and_then(|input| {
                    input
                        .presentation_illumination_luminosity_w
                        .map(|luminosity_w| (luminosity_w, input.scene_light_color()))
                })
            };
            if let Some((luminosity_w, color)) = light_inputs {
                light.intensity = solar_luminous_power_lm(luminosity_w);
                light.color = color;
            }
        }
    }
}

fn prewarp_orbit_points(
    points: &[Vec3],
    compensated_points: &mut Vec<Vec3>,
    clip_from_world: Mat4,
    lensing: BlackHoleLensingSettings,
) {
    compensated_points.clear();
    if lensing.view.z < 0.5 || lensing.lens.w <= 0.0 || lensing.lens.z <= 0.0 {
        compensated_points.extend_from_slice(points);
        return;
    }

    let world_from_clip = clip_from_world.inverse();
    if !world_from_clip.is_finite() {
        compensated_points.extend_from_slice(points);
        return;
    }

    compensated_points.reserve(points.len());
    for &point in points {
        let clip = clip_from_world * point.extend(1.0);
        if !clip.is_finite() || clip.w <= 0.0 {
            compensated_points.push(point);
            continue;
        }

        let ndc = clip.truncate() / clip.w;
        let uv = Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        // The lens pass samples this source UV for the desired final UV. Drawing there keeps
        // the guide visually straight and depth-tests it against the same opaque-world sample.
        let source_uv = lensing.source_uv_for_unwarped_overlay(uv);
        let source_ndc = Vec3::new(source_uv.x * 2.0 - 1.0, 1.0 - source_uv.y * 2.0, ndc.z);
        let source_world = world_from_clip * source_ndc.extend(1.0);
        if !source_world.is_finite() || source_world.w <= 0.0 {
            compensated_points.push(point);
            continue;
        }
        compensated_points.push(source_world.truncate() / source_world.w);
    }
}

fn with_reveal_opacity(color: Color, reveal: f32) -> Color {
    let color = color.to_srgba();
    Color::srgba(color.red, color.green, color.blue, color.alpha * reveal)
}

fn star_light_range_display_units(star_position: DVec3, presentation: &PresentationState) -> f32 {
    let farthest_surface = presentation
        .system_display_positions
        .iter()
        .copied()
        .zip(presentation.display_radii.iter().copied())
        .map(|(body_position, body_radius)| {
            star_position.distance(body_position) + f64::from(body_radius.max(0.0))
        })
        .filter(|distance| distance.is_finite())
        .fold(0.0_f64, f64::max);
    let required_range = farthest_surface * STAR_LIGHT_RANGE_MARGIN_MULTIPLIER;
    if required_range.is_finite() && required_range <= f64::from(f32::MAX) {
        required_range.max(f64::from(STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS)) as f32
    } else {
        STAR_LIGHT_MINIMUM_RANGE_DISPLAY_UNITS
    }
}
