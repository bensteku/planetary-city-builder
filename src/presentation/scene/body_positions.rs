use super::ring_aware_orbits::{MoonOrbitMapping, map_moon_orbit_offset, moon_orbit_mapping};
use super::{
    apparent_extent::body_visual_extent, appearance::presentation_illumination_gain,
    camera_aim::camera_transform, state::PresentationState,
    stellar_visual_scale::StellarVisualScaleGroups,
};
use crate::presentation::{
    DisplayScale,
    navigation::{NavigationMode, NavigationState},
};
use crate::universe::{BodyKind, BodyRecord, OrbitalFrameRecord, OrbitalPosition};
use bevy::math::{DVec3, Vec3};
use bevy::prelude::Query;

/// Dimensionless multiplier on a minor moon's adaptive display-space radius while its host is focused.
pub(in crate::presentation) const ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR: f32 = 1.0 / 3.0;

pub(super) fn update_body_positions(
    elapsed_seconds: f64,
    display_scale: &DisplayScale,
    context_spacing_scale: f32,
    navigation: &NavigationState,
    presentation: &mut PresentationState,
    body_records: &Query<&BodyRecord>,
    frame_records: &Query<&OrbitalFrameRecord>,
) {
    let active_camera_transform = camera_transform(navigation, presentation);
    let camera_position = active_camera_transform.translation;
    let view_direction = active_camera_transform.forward().as_vec3();
    let tan_half_fov = (std::f32::consts::FRAC_PI_4 * 0.5).tan();
    let focused_body_id = matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    )
    .then_some(navigation.selected_body)
    .flatten();
    let focused_body_link = focused_body_id.and_then(|body_id| {
        let body_link = presentation
            .bodies
            .iter()
            .find(|body| body.body_id == body_id)?;
        Some(body_link)
    });
    let minor_zoom_active = focused_body_link.is_some_and(|body| body.kind == BodyKind::MinorMoon);
    let focused_parent_id = focused_body_link.and_then(|body_link| {
        let body = body_records.get(body_link.domain_entity).ok()?;
        matches!(
            body.kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        )
        .then_some(body.parent)
        .flatten()
    });
    let focused_major_moon_host_id = focused_body_link
        .filter(|focused| matches!(focused.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .and(focused_parent_id);
    let stellar_visual_scale_groups =
        StellarVisualScaleGroups::new(presentation, body_records, frame_records, focused_body_id);

    for index in 0..presentation.bodies.len() {
        let (
            body_id,
            body_kind,
            domain_entity,
            parent_index,
            parent_frame_index,
            previous_presentation_radius,
        ) = {
            let body_link = &presentation.bodies[index];
            (
                body_link.body_id,
                body_link.kind,
                body_link.domain_entity,
                body_link.parent_index,
                body_link.parent_frame_index,
                body_link.presentation_radius,
            )
        };
        let parent_system_display_position = parent_index
            .and_then(|parent_index| {
                presentation
                    .system_display_positions
                    .get(parent_index)
                    .copied()
            })
            .or_else(|| {
                parent_frame_index.and_then(|parent_index| {
                    presentation
                        .frame_system_display_positions
                        .get(parent_index)
                        .copied()
                })
            })
            .unwrap_or(DVec3::ZERO);
        let parent_physical_position_m = parent_index
            .and_then(|parent_index| presentation.physical_positions_m.get(parent_index).copied())
            .or_else(|| {
                parent_frame_index.and_then(|parent_index| {
                    presentation
                        .frame_physical_positions_m
                        .get(parent_index)
                        .copied()
                })
            })
            .unwrap_or(DVec3::ZERO);
        let Ok(body) = body_records.get(domain_entity) else {
            presentation.bodies[index].local_orbit_bound = 0.0;
            presentation.bodies[index].local_orbit_display_scale = 1.0;
            presentation.bodies[index].presentation_orbit_scale_factor = f64::NAN;
            presentation
                .system_display_positions
                .push(parent_system_display_position);
            presentation
                .physical_positions_m
                .push(parent_physical_position_m);
            presentation
                .display_radii
                .push(previous_presentation_radius);
            let parent_bound = parent_index
                .and_then(|parent_index| presentation.orbit_bounds.get(parent_index).copied())
                .or_else(|| {
                    parent_frame_index.and_then(|parent_index| {
                        presentation.frame_orbit_bounds.get(parent_index).copied()
                    })
                })
                .unwrap_or(0.0);
            let bound = parent_bound + previous_presentation_radius;
            presentation.orbit_bounds.push(bound);
            presentation.system_pan_radius = presentation.system_pan_radius.max(bound);
            continue;
        };

        let presentation_radius =
            display_scale.map_body_radius_blended(body.radius_m, body.kind, 0.0);
        presentation.bodies[index].presentation_radius = presentation_radius;

        let is_moon = matches!(
            body.kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        );
        let preserves_focused_moon_context = is_moon
            && (focused_body_id == Some(body_id)
                || focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id))
                || (body.kind == BodyKind::MinorMoon && body.parent == focused_major_moon_host_id));
        let body_orbit_blend = if preserves_focused_moon_context && !minor_zoom_active {
            display_scale.mode_weight(crate::presentation::ScaleMode::Physical)
        } else {
            display_scale.blend()
        };
        let orbit_mapping = parent_index
            .and_then(|parent_index| {
                let parent_link = presentation.bodies.get(parent_index)?;
                let parent_body = body_records.get(parent_link.domain_entity).ok()?;
                let parent_display_radius = presentation
                    .display_radii
                    .get(parent_index)
                    .copied()
                    .unwrap_or(parent_link.presentation_radius);
                Some(if is_moon {
                    moon_orbit_mapping(
                        display_scale,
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
                })
            })
            .unwrap_or(MoonOrbitMapping {
                parent_display_radius: 0.0,
                orbit_display_scale: 1.0,
            });
        let orbit_clearance_scale = presentation.bodies[index].orbit_clearance_scale;
        presentation.bodies[index].local_orbit_display_scale =
            orbit_mapping.orbit_display_scale * orbit_clearance_scale;

        let orbit_positions = match (parent_index, parent_frame_index, body.orbit) {
            (Some(parent_index), None, Some(orbit)) => {
                let parent = &presentation.bodies[parent_index];
                if let Ok(parent_body) = body_records.get(parent.domain_entity) {
                    // Dimensionless multiplier on display-space orbit offsets, never physical meters.
                    let spacing_scale = if is_moon { 1.0 } else { context_spacing_scale };
                    match orbit.position_at_seconds(
                        parent_body.mass_kg,
                        body.mass_kg,
                        elapsed_seconds,
                    ) {
                        Ok(local_position_m) => {
                            let mapped_offset = map_moon_orbit_offset(
                                display_scale,
                                local_position_m,
                                body,
                                parent_body,
                                presentation_radius,
                                body_orbit_blend,
                                orbit_mapping,
                            ) * spacing_scale
                                * orbit_clearance_scale;
                            (
                                parent_system_display_position + mapped_offset.as_dvec3(),
                                parent_physical_position_m
                                    + DVec3::new(
                                        local_position_m.x_m,
                                        local_position_m.y_m,
                                        local_position_m.z_m,
                                    ),
                                display_mapping_scale(local_position_m, mapped_offset),
                            )
                        }
                        Err(error) => {
                            error!("could not evaluate orbit for {}: {error}", body_id);
                            (
                                parent_system_display_position,
                                parent_physical_position_m,
                                f64::NAN,
                            )
                        }
                    }
                } else {
                    (
                        parent_system_display_position,
                        parent_physical_position_m,
                        f64::NAN,
                    )
                }
            }
            (None, Some(frame_index), Some(orbit)) => {
                let frame_link = &presentation.frames[frame_index];
                if let Ok(parent_frame) = frame_records.get(frame_link.domain_entity) {
                    match orbit.position_at_seconds_with_total_mass(
                        parent_frame.mass_kg
                            + if body.kind.is_system_center() {
                                0.0
                            } else {
                                body.mass_kg
                            },
                        elapsed_seconds,
                    ) {
                        Ok(local_position_m) => {
                            let mapping_kind = if body.kind.is_system_center() {
                                BodyKind::RockyPlanet
                            } else {
                                body_kind
                            };
                            let mapped_offset = display_scale.map_orbital_offset_blended(
                                local_position_m,
                                mapping_kind,
                                0.0,
                                presentation_radius,
                                body_orbit_blend,
                            ) * context_spacing_scale
                                * orbit_clearance_scale;
                            (
                                parent_system_display_position + mapped_offset.as_dvec3(),
                                parent_physical_position_m
                                    + DVec3::new(
                                        local_position_m.x_m,
                                        local_position_m.y_m,
                                        local_position_m.z_m,
                                    ),
                                display_mapping_scale(local_position_m, mapped_offset),
                            )
                        }
                        Err(error) => {
                            error!("could not evaluate orbit for {}: {error}", body_id);
                            (
                                parent_system_display_position,
                                parent_physical_position_m,
                                f64::NAN,
                            )
                        }
                    }
                } else {
                    (
                        parent_system_display_position,
                        parent_physical_position_m,
                        f64::NAN,
                    )
                }
            }
            (None, None, None) => (DVec3::ZERO, DVec3::ZERO, 1.0),
            _ => {
                error!("invalid orbital parent relation for {}", body_id);
                (DVec3::ZERO, DVec3::ZERO, f64::NAN)
            }
        };
        let (system_display_position, physical_position_m, presentation_orbit_scale_factor) =
            orbit_positions;
        let render_local_position =
            (system_display_position - presentation.render_frame.origin_display).as_vec3();
        presentation.bodies[index].presentation_orbit_scale_factor =
            presentation_orbit_scale_factor;
        let holds_adaptive_context = focused_body_id == Some(body_id)
            || focused_parent_id == Some(body_id)
            || (is_moon
                && focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id)));
        let body_radius_blend = if holds_adaptive_context && !minor_zoom_active {
            display_scale.mode_weight(crate::presentation::ScaleMode::Physical)
        } else if minor_zoom_active {
            display_scale.blend()
        } else {
            display_scale.body_radius_blend(
                render_local_position,
                camera_position,
                view_direction,
                tan_half_fov,
            )
        };
        let radius_blend = if body_kind == BodyKind::Star {
            stellar_visual_scale_groups
                .group_for(body_id)
                .map(|(anchor_index, group_is_focused)| {
                    if group_is_focused && !minor_zoom_active {
                        display_scale.mode_weight(crate::presentation::ScaleMode::Physical)
                    } else if minor_zoom_active {
                        display_scale.blend()
                    } else {
                        display_scale.body_radius_blend(
                            (presentation.frame_system_display_positions[anchor_index]
                                - presentation.render_frame.origin_display)
                                .as_vec3(),
                            camera_position,
                            view_direction,
                            tan_half_fov,
                        )
                    }
                })
                .unwrap_or(body_radius_blend)
        } else {
            body_radius_blend
        };
        let mut display_radius =
            display_scale.map_body_radius_blended(body.radius_m, body_kind, radius_blend);
        if body_kind == BodyKind::MinorMoon
            && (body.parent == focused_body_id || body.parent == focused_major_moon_host_id)
        {
            let adaptive_weight =
                display_scale.mode_weight(crate::presentation::ScaleMode::Adaptive);
            let focus_factor =
                1.0 + (ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR - 1.0) * adaptive_weight;
            display_radius *= focus_factor;
        }
        presentation
            .system_display_positions
            .push(system_display_position);
        presentation.display_radii.push(display_radius);
        presentation.physical_positions_m.push(physical_position_m);

        let parent_bound = parent_index
            .and_then(|parent_index| presentation.orbit_bounds.get(parent_index).copied())
            .or_else(|| {
                parent_frame_index.and_then(|parent_index| {
                    presentation.frame_orbit_bounds.get(parent_index).copied()
                })
            })
            .unwrap_or(0.0);
        let local_orbit_bound = body.orbit.map_or(0.0, |orbit| {
            let apoapsis = OrbitalPosition {
                x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
                y_m: 0.0,
                z_m: 0.0,
            };
            let mapped_apoapsis = if let Some(parent_index) = parent_index
                && let Some(parent_link) = presentation.bodies.get(parent_index)
                && let Ok(parent_body) = body_records.get(parent_link.domain_entity)
            {
                map_moon_orbit_offset(
                    display_scale,
                    apoapsis,
                    body,
                    parent_body,
                    presentation_radius,
                    body_orbit_blend,
                    orbit_mapping,
                )
            } else {
                display_scale.map_orbital_offset_blended(
                    apoapsis,
                    if body.kind.is_system_center() {
                        BodyKind::RockyPlanet
                    } else {
                        body_kind
                    },
                    orbit_mapping.parent_display_radius,
                    presentation_radius,
                    body_orbit_blend,
                ) * orbit_mapping.orbit_display_scale
            };
            let spacing_scale = if is_moon { 1.0 } else { context_spacing_scale };
            mapped_apoapsis.length() * spacing_scale * orbit_clearance_scale
        });
        presentation.bodies[index].local_orbit_bound = local_orbit_bound;
        let orbit_bound = parent_bound
            + local_orbit_bound
            + body_visual_extent(
                body,
                display_radius,
                presentation.bodies[index].interaction_envelope,
            );
        presentation.orbit_bounds.push(orbit_bound);
        presentation.system_pan_radius = presentation.system_pan_radius.max(orbit_bound);
    }

    super::focused_major_moon_positions::apply_focused_major_moon_positions(
        focused_body_id,
        display_scale.mode_weight(crate::presentation::ScaleMode::Presentation),
        presentation,
    );

    for index in 0..presentation.bodies.len() {
        let body_link = &presentation.bodies[index];
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            continue;
        };
        let Some(physical_position_m) = presentation.physical_positions_m.get(index).copied()
        else {
            continue;
        };
        let Some(system_display_position) =
            presentation.system_display_positions.get(index).copied()
        else {
            continue;
        };
        let is_moon = matches!(
            body.kind,
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
        );
        let preserves_focused_moon_context = is_moon
            && (focused_body_id == Some(body.id)
                || focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id))
                || (body.kind == BodyKind::MinorMoon && body.parent == focused_major_moon_host_id));
        let body_orbit_blend = if preserves_focused_moon_context && !minor_zoom_active {
            display_scale.mode_weight(crate::presentation::ScaleMode::Physical)
        } else {
            display_scale.blend()
        };
        presentation.bodies[index].lighting_gain = presentation_illumination_gain(
            body.kind,
            physical_position_m,
            system_display_position,
            body_orbit_blend,
            presentation,
            body_records,
        );
        // The scale-aware shadow index updates this after render positions are finalized.
        presentation.bodies[index].stellar_illumination_visibility = 1.0;
    }
}

fn display_mapping_scale(physical_offset: OrbitalPosition, display_offset: Vec3) -> f64 {
    // Returns a dimensionless ratio: display units / physical display units (10^10 meters).
    let physical_distance_display = physical_offset
        .x_m
        .hypot(physical_offset.y_m)
        .hypot(physical_offset.z_m)
        / DisplayScale::METERS_PER_DISPLAY_UNIT;
    if physical_distance_display > 0.0 && physical_distance_display.is_finite() {
        f64::from(display_offset.length()) / physical_distance_display
    } else {
        f64::NAN
    }
}

use bevy::prelude::*;
