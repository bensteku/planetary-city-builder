use bevy::ecs::system::In;
use bevy::prelude::{Camera, GlobalTransform, With, World};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

use super::super::{
    actions::{ACTION_SCHEMA_VERSION, PresentationViewMode},
    scene::{
        ACCRETION_DISK_REVEAL_DURATION, ACCRETION_DISK_REVEAL_START,
        DISTANCE_COMPRESSION_REFERENCE_DISTANCE_M, INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND,
        INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION, INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP,
        INTERSTELLAR_DISPLAY_UNITS_AT_REFERENCE_DISTANCE, INTERSTELLAR_DISTANCE_PRESENTATION_SCALE,
        INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE, INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
        INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE, INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
        INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES,
        INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS,
        INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU, INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND,
        InterstellarTransitionDriver, InterstellarViewState, MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS,
        MINOR_MOON_EXTENT_SPAN, MINOR_MOON_REVEAL_DURATION, MINOR_MOON_REVEAL_START,
        ORBIT_INDICATOR_REVEAL_DELAY, ORBIT_INDICATOR_REVEAL_DURATION, ORBITING_BODY_EXTENT_SPAN,
        ORBITING_BODY_REVEAL_DURATION, ORBITING_BODY_REVEAL_START, SECONDARY_CENTER_EXTENT_SPAN,
        SECONDARY_CENTER_REVEAL_DURATION, SECONDARY_CENTER_REVEAL_START,
        STAR_POINT_CUE_DIAMETER_PX, SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS, SystemCamera,
        SystemCenterMarkerComponent, SystemCenterMarkerComposition, SystemMarker,
        pick_system_marker,
    },
};
use super::rejected;
use crate::universe::GlobalUniverse;

const DEFAULT_MARKER_COUNT: u16 = 32;
pub(super) const MAX_MARKER_QUERY_COUNT: u16 = 128;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkerQueryRequest {
    schema_version: u32,
    #[serde(default = "default_marker_count")]
    marker_count: u16,
    #[serde(default)]
    marker_start: u32,
    #[serde(default)]
    measure_pick_at_view_center: bool,
}

pub(super) fn query_interstellar_markers(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: MarkerQueryRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => {
            return Ok(rejected(&format!("invalid marker query request: {error}")));
        }
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if !(1..=MAX_MARKER_QUERY_COUNT).contains(&request.marker_count) {
        return Ok(rejected(&format!(
            "marker_count must be from 1 through {MAX_MARKER_QUERY_COUNT}"
        )));
    }

    let Some(universe) = world.get_resource::<GlobalUniverse>() else {
        return Ok(rejected("global universe state is not installed"));
    };
    let catalog_system_count = universe.system_count();
    if request.measure_pick_at_view_center
        && world
            .get_resource::<InterstellarViewState>()
            .is_none_or(|view_state| view_state.mode() != PresentationViewMode::Interstellar)
    {
        return Ok(rejected(
            "measure_pick_at_view_center requires the interstellar view",
        ));
    }
    let pick_probe = request
        .measure_pick_at_view_center
        .then(|| measure_pick_at_view_center(world));
    let Some(view_state) = world.get_resource::<InterstellarViewState>() else {
        return Ok(rejected("interstellar view state is not installed"));
    };
    let markers = view_state.marker_records();
    if request.marker_start as usize > markers.len() {
        return Ok(rejected(&format!(
            "marker_start {} is past the selectable marker count {}",
            request.marker_start,
            markers.len()
        )));
    }

    let marker_slice = markers
        .iter()
        .skip(request.marker_start as usize)
        .take(usize::from(request.marker_count))
        .map(marker_json)
        .collect::<Vec<_>>();
    let next_marker_start = request.marker_start as usize + marker_slice.len();
    let next_start = (next_marker_start < markers.len())
        .then_some(request.marker_start + marker_slice.len() as u32);
    let profile = view_state.marker_performance();
    let camera = view_state.camera_snapshot().map(|camera| {
        json!({
            "target_display_units_from_catalog_center": [
                camera.target_du.x,
                camera.target_du.y,
                camera.target_du.z
            ],
            "yaw_rad": camera.yaw_rad,
            "pitch_rad": camera.pitch_rad,
            "distance_display_units": camera.distance_du
        })
    });
    let system_lock = view_state.system_lock().map(|lock| {
        json!({
            "system_id": lock.system_id.0,
            "selection_source": lock.source.as_str(),
            "center_distance_viewport_heights": lock.center_distance_viewport_heights,
            "approach_progress": lock.approach_progress,
            "marker_opacity": lock.marker_opacity(),
            "driver": lock.driver.map(InterstellarTransitionDriver::as_str)
        })
    });
    let target_preparation = (view_state.mode() == PresentationViewMode::Interstellar)
        .then(|| view_state.system_lock())
        .flatten()
        .map(|lock| {
            json!({
                "system_id": lock.system_id.0,
                "status": if view_state.is_system_handoff_prepared(lock.system_id) {
                    "ready"
                } else {
                    "not_ready"
                }
            })
        });
    let soft_acquisition = view_state.soft_acquisition().map(|acquisition| {
        json!({
            "system_id": acquisition.system_id.0,
            "selection_source": acquisition.source.as_str(),
            "center_distance_viewport_heights": acquisition.center_distance_viewport_heights,
            "aim_progress": acquisition.aim_progress,
            "aim_goal_progress": acquisition.aim_goal_progress
        })
    });
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "view_mode": view_state.mode().as_str(),
        "selected_system_id": view_state.selected_system_id().map(|system_id| system_id.0),
        "selected_system_selection_source": view_state.selected_system_source().map(|source| source.as_str()),
        "system_lock_distance_display_units": INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU,
        "system_lock": system_lock,
        "interstellar_transition": interstellar_transition_json(view_state),
        "target_preparation": target_preparation,
        "soft_acquisition": soft_acquisition,
        "system_acquisition_tuning": {
            "distance_band_outer_display_units": INTERSTELLAR_SYSTEM_ACQUISITION_DISTANCE_DU,
            "capture_radius_viewport_heights": INTERSTELLAR_SYSTEM_ACQUISITION_RADIUS_VIEWPORT_HEIGHTS,
            "aim_response_per_second": INTERSTELLAR_SYSTEM_SOFT_AIM_RESPONSE_PER_SECOND,
            "maximum_projection_samples_per_zoom": INTERSTELLAR_SYSTEM_ACQUISITION_MAX_PROJECTION_SAMPLES
        },
        "catalog_system_count": catalog_system_count,
        "selectable_marker_count": markers.len(),
        "marker_envelope_radius_display_units": SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS,
        "background_star_point_cue_diameter_px": STAR_POINT_CUE_DIAMETER_PX,
        "distance_mapping": {
            "presentation_scale": INTERSTELLAR_DISTANCE_PRESENTATION_SCALE,
            "reference_distance_m": DISTANCE_COMPRESSION_REFERENCE_DISTANCE_M,
            "display_units_at_reference_distance": INTERSTELLAR_DISPLAY_UNITS_AT_REFERENCE_DISTANCE,
            "maximum_display_radius_display_units": MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS
        },
        "camera_reference_plane": "fixed_galactic_xy",
        "camera_catalog_fit_fraction": INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION,
        "pulsar_beam_presentation": {
            "length_body_radii": INTERSTELLAR_PULSAR_BEAM_LENGTH_BODY_RADII,
            "profile_phase_delay_scale": INTERSTELLAR_PULSAR_BEAM_PHASE_DELAY_SCALE,
            "profile_irregularity_scale": INTERSTELLAR_PULSAR_BEAM_IRREGULARITY_SCALE
        },
        "camera": camera,
        "marker_start": request.marker_start,
        "marker_count": marker_slice.len(),
        "markers": marker_slice,
        "next_start": next_start,
        "pick_probe": pick_probe,
        "development_profile": {
            "catalog_prepare_ms": profile.catalog_prepare_ms,
            "proxy_command_build_ms": profile.proxy_command_build_ms,
            "marker_proxy_count": profile.marker_proxy_count,
            "unique_material_count": profile.unique_material_count,
            "last_pick_test_ms": profile.last_pick_test_ms,
            "maximum_pick_test_ms": profile.maximum_pick_test_ms,
            "pick_sample_count": profile.pick_sample_count
        }
    }))
}

pub(super) fn interstellar_transition_json(view_state: &InterstellarViewState) -> Value {
    let lock = view_state.system_lock();
    let phase = lock.map_or("unlocked", |lock| {
        if lock.approach_progress <= 0.0 {
            if lock
                .animated_target_progress
                .is_some_and(|target| target > 0.0)
                || view_state.mode() == PresentationViewMode::System
            {
                "approaching"
            } else {
                "locked"
            }
        } else if lock.approach_progress >= 1.0 {
            if lock.driver.is_some() && lock.animated_target_progress == Some(0.0) {
                "returning"
            } else if view_state.mode() == PresentationViewMode::System {
                "system"
            } else {
                "returning"
            }
        } else {
            let returning = lock.driver.is_some()
                && lock
                    .animated_target_progress
                    .is_some_and(|target| target < lock.approach_progress);
            if returning {
                "returning"
            } else {
                "approaching"
            }
        }
    });
    let settled_view_mode = lock
        .and_then(|lock| {
            ((lock.approach_progress <= 0.0
                && view_state.mode() == PresentationViewMode::Interstellar)
                || (lock.approach_progress >= 1.0
                    && view_state.mode() == PresentationViewMode::System))
                .then(|| view_state.mode().as_str())
        })
        .or_else(|| lock.is_none().then(|| view_state.mode().as_str()));

    json!({
        "settled_view_mode": settled_view_mode,
        "view_mode": view_state.mode().as_str(),
        "lock_phase": phase,
        "locked_system_id": lock.map(|lock| lock.system_id.0),
        "target_selection_source": lock.map(|lock| lock.source.as_str()),
        "center_distance_viewport_heights": lock.and_then(|lock| lock.center_distance_viewport_heights),
        "progress": lock.map(|lock| lock.approach_progress),
        "last_progress_direction": lock.and_then(|lock| {
            lock.last_progress_direction.map(|direction| {
                if direction > 0 {
                    "toward_system"
                } else {
                    "toward_interstellar"
                }
            })
        }),
        "driver": lock.and_then(|lock| lock.driver.map(InterstellarTransitionDriver::as_str)),
        "animated_target_progress": lock.and_then(|lock| lock.animated_target_progress),
        "tuning": {
            "lock_distance_display_units": INTERSTELLAR_SYSTEM_LOCK_DISTANCE_DU,
            "camera_log_distance_per_wheel_step": INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP,
            "progress_per_presentation_second": INTERSTELLAR_APPROACH_PROGRESS_PER_SECOND,
            "reveal": {
                "secondary_center_start_progress": SECONDARY_CENTER_REVEAL_START,
                "secondary_center_extent_span": SECONDARY_CENTER_EXTENT_SPAN,
                "secondary_center_duration": SECONDARY_CENTER_REVEAL_DURATION,
                "orbiting_body_start_progress": ORBITING_BODY_REVEAL_START,
                "orbiting_body_extent_span": ORBITING_BODY_EXTENT_SPAN,
                "orbiting_body_duration": ORBITING_BODY_REVEAL_DURATION,
                "minor_moon_start_progress": MINOR_MOON_REVEAL_START,
                "minor_moon_extent_span": MINOR_MOON_EXTENT_SPAN,
                "minor_moon_duration": MINOR_MOON_REVEAL_DURATION,
                "accretion_disk_start_progress": ACCRETION_DISK_REVEAL_START,
                "accretion_disk_duration": ACCRETION_DISK_REVEAL_DURATION,
                "orbit_indicator_delay": ORBIT_INDICATOR_REVEAL_DELAY,
                "orbit_indicator_duration": ORBIT_INDICATOR_REVEAL_DURATION
            }
        }
    })
}

fn measure_pick_at_view_center(world: &mut World) -> Value {
    let camera_data = {
        let mut query = world.query_filtered::<(&Camera, &GlobalTransform), With<SystemCamera>>();
        query
            .iter(world)
            .next()
            .map(|(camera, transform)| (camera.clone(), *transform))
    };
    let Some((camera, camera_transform)) = camera_data else {
        return json!({"status": "unavailable", "reason": "system camera is not installed"});
    };
    let Some(viewport_size) = camera.logical_viewport_size() else {
        return json!({"status": "unavailable", "reason": "camera has no logical viewport"});
    };

    let mut markers = world.query::<(&SystemMarker, &GlobalTransform)>();
    let started = Instant::now();
    let selected_system_id = pick_system_marker(
        &camera,
        &camera_transform,
        viewport_size * 0.5,
        markers.iter(world),
    );
    json!({
        "status": "measured",
        "cursor_logical_px": [viewport_size.x * 0.5, viewport_size.y * 0.5],
        "selected_system_id": selected_system_id.map(|system_id| system_id.0),
        "elapsed_ms": started.elapsed().as_secs_f64() * 1_000.0
    })
}

fn marker_json(marker: &super::super::scene::SystemMarkerDerivation) -> Value {
    let (composition, components) = match &marker.composition {
        SystemCenterMarkerComposition::Single(component) => {
            ("single", std::slice::from_ref(component))
        }
        SystemCenterMarkerComposition::Compressed(components) => {
            ("compressed", components.as_slice())
        }
        SystemCenterMarkerComposition::DominantRepresentative(component) => {
            ("dominant_representative", std::slice::from_ref(component))
        }
    };
    json!({
        "system_id": marker.system_id.0,
        "position_display_units_from_starfield_origin": [
            marker.position_du.x,
            marker.position_du.y,
            marker.position_du.z
        ],
        "system_to_starfield_rotation_xyzw": [
            marker.rotation.x,
            marker.rotation.y,
            marker.rotation.z,
            marker.rotation.w
        ],
        "composition": composition,
        "centers": components.iter().map(center_json).collect::<Vec<_>>()
    })
}

fn center_json(component: &SystemCenterMarkerComponent) -> Value {
    let appearance = component.appearance;
    json!({
        "body_id": component.body_id.to_string(),
        "kind": appearance.kind.as_str(),
        "profile_version": appearance.profile_version,
        "profile_seed": appearance.profile_seed,
        "physical_radius_m": appearance.physical_radius_m,
        "display_color_srgb": appearance.display_color_srgb(),
        "offset_in_envelope_radii": component.offset_in_envelope_radii,
        "radius_fraction_of_envelope": component.radius_fraction_of_envelope
    })
}

fn default_marker_count() -> u16 {
    DEFAULT_MARKER_COUNT
}
