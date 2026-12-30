use std::collections::{HashMap, HashSet};

use super::config::StarfieldViewConfig;
use super::system_cues::{SystemStarfieldCueFrame, append_system_starfield_cues};
use super::system_sources::SystemStarfieldSourceCatalog;
use crate::{
    presentation::scene::{
        interstellar_view::{InterstellarViewState, SystemMarker},
        screen_space_cues::{
            DistantCueInputs, SyntheticStarPointMapping, fixture_star_point_input,
            synthetic_star_point_input,
        },
        star_clusters::append_cluster_point_sources,
        starfield_dust::transmission,
        state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
    },
    starfield::{
        StarfieldFixture, StarfieldFixtureId, StarfieldOffsetM, StarfieldPositionM,
        StarfieldSourceId, StarfieldViewInput, SyntheticBackgroundStar,
    },
    universe::{GeneratedSystemMetadata, GlobalUniverse, SystemId},
};
use bevy::prelude::*;

const DIRECTION_LATITUDE_BANDS: usize = 18;
const DIRECTION_LONGITUDE_BANDS: usize = 36;
const DIRECTION_CELL_RADIUS_RAD: f64 = 0.139_626_340_159_546_36;
/// Meters per parsec; physical starfield distances are converted to parsecs for distance modulus.
const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;
/// Sun's absolute Gaia G magnitude at 10 pc (Casagrande & VandenBerg 2018).
const SOL_ABSOLUTE_MAGNITUDE_G: f64 = 4.67;
/// Sun's Gaia BP-RP color index (Casagrande & VandenBerg 2018).
const SOL_BP_RP_COLOR_INDEX: f64 = 0.82;

pub(super) struct StarfieldDirectionIndex {
    cells: Vec<Vec<usize>>,
}

impl StarfieldDirectionIndex {
    pub(super) fn build(
        synthetic_stars: &[SyntheticBackgroundStar],
        view_input: StarfieldViewInput,
    ) -> Self {
        let cell_count = DIRECTION_LATITUDE_BANDS * DIRECTION_LONGITUDE_BANDS;
        let mut cells: Vec<Vec<usize>> = (0..cell_count).map(|_| Vec::new()).collect();
        for (index, star) in synthetic_stars.iter().enumerate() {
            let Some(direction) =
                direction_from_observer(view_input.observer_position_m, star.position_m)
            else {
                continue;
            };
            cells[direction_cell(direction)].push(index);
        }
        Self { cells }
    }
}

pub(in crate::presentation::scene) fn update_distant_starfield_candidates(
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    presentation: Res<PresentationState>,
    starfield_view: Option<Res<StarfieldViewConfig>>,
    global_universe: Option<Res<GlobalUniverse>>,
    metadata: Res<GeneratedSystemMetadata>,
    view_state: Res<InterstellarViewState>,
    system_markers: Query<&SystemMarker>,
    mut distant_inputs: ResMut<DistantCueInputs>,
    mut seen_sources: Local<HashSet<StarfieldSourceId>>,
    mut system_sources: Local<SystemStarfieldSourceCatalog>,
    mut marker_screen_positions: Local<HashMap<SystemId, (Vec2, usize)>>,
) {
    let Some(starfield_view) = starfield_view else {
        distant_inputs.begin_frame(0, 0);
        return;
    };
    let (camera, camera_global_transform, projection) = *camera;
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let Some((vertical_fov, far_plane)) = perspective_limits(projection) else {
        distant_inputs.begin_frame(0, 0);
        return;
    };
    let camera_transform = camera_global_transform.compute_transform();
    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let Some(proxy_depth) = background_proxy_depth(
        far_plane,
        camera_position,
        camera_forward,
        &presentation.display_positions,
        &presentation.display_radii,
    ) else {
        distant_inputs.begin_frame(0, 0);
        return;
    };
    if viewport.x == 0 || viewport.y == 0 || !camera_forward.is_finite() {
        distant_inputs.begin_frame(0, 0);
        return;
    }

    let settings = starfield_view.settings;
    let active_view_input = view_state.transition_starfield_view_input(starfield_view.view_input);
    distant_inputs.begin_frame(
        settings.maximum_candidates_examined,
        settings.maximum_rendered_cues,
    );
    let camera_forward_starfield = active_view_input
        .system_to_starfield_rotation
        .system_to_starfield(StarfieldOffsetM::new(
            f64::from(camera_forward.x),
            f64::from(camera_forward.y),
            f64::from(camera_forward.z),
        ));
    let Some(camera_forward_starfield) = camera_forward_starfield else {
        distant_inputs.begin_frame(0, 0);
        return;
    };
    let candidate_cone = view_cone_half_angle(vertical_fov, viewport);
    let maximum_cell_angle = candidate_cone + DIRECTION_CELL_RADIUS_RAD;
    let minimum_dot = maximum_cell_angle.min(std::f64::consts::PI).cos();
    let camera_forward_starfield = StarfieldDirection::from_offset(camera_forward_starfield);
    let mapping = settings.point_mapping();
    let dust_masks = starfield_view.dust_cloud_masks_at(active_view_input);
    let mut examined = 0;
    if let Some(universe) = global_universe.as_ref() {
        if universe.is_changed() || !system_sources.is_initialized() {
            system_sources.synchronize(universe);
        }
        if let Some(progress) = view_state.system_starfield_cue_progress()
            && progress > 0.0
        {
            examined += append_system_starfield_cues(
                SystemStarfieldCueFrame {
                    camera_transform,
                    source_camera_transform: view_state.source_interstellar_transform(),
                    starfield_view: &starfield_view,
                    dust_masks: &dust_masks,
                    view_input: active_view_input,
                    active_system_id: metadata.id,
                    progress,
                    proxy_depth,
                    vertical_fov_rad: vertical_fov,
                    viewport,
                    settings,
                },
                system_sources.sources(),
                &system_markers,
                &mut marker_screen_positions,
                &mut distant_inputs,
            );
        }
    }
    if let Some(input) = sol_fixture_point_input(
        starfield_view.sol_fixture,
        active_view_input,
        camera_position,
        proxy_depth,
        mapping,
    ) {
        if distant_inputs.push(input) {
            examined += 1;
        }
    }
    examined += append_cluster_point_sources(
        &starfield_view,
        active_view_input,
        camera_position,
        proxy_depth,
        mapping,
        &dust_masks,
        &mut distant_inputs,
    );

    seen_sources.clear();
    let target_view: &StarfieldViewConfig = starfield_view.as_ref();
    let source_view = view_state
        .transition_source_starfield()
        .filter(|source_view| source_view.shares_star_population(target_view));
    let progress = view_state
        .system_lock()
        .map_or(0.0, |lock| lock.approach_progress);
    let candidate_views = if progress < 0.5 {
        [source_view, Some(target_view)]
    } else {
        [Some(target_view), source_view]
    };
    for candidate_view in candidate_views.into_iter().flatten() {
        'cells: for (cell_index, candidates) in
            candidate_view.direction_index.cells.iter().enumerate()
        {
            if !cell_intersects_view(cell_index, camera_forward_starfield, minimum_dot) {
                continue;
            }
            for &star_index in candidates {
                if examined >= settings.maximum_candidates_examined {
                    break 'cells;
                }
                examined += 1;
                let star = candidate_view.synthetic_stars[star_index];
                if !seen_sources.insert(star.id) {
                    continue;
                }
                let source_offset = star
                    .position_m
                    .offset_from(active_view_input.observer_position_m);
                let Some(distance_m) = source_offset.length_m() else {
                    continue;
                };
                if distance_m <= 0.0 {
                    continue;
                }
                let direction_starfield = StarfieldOffsetM::new(
                    source_offset.x_m / distance_m,
                    source_offset.y_m / distance_m,
                    source_offset.z_m / distance_m,
                );
                let Some(system_direction) = active_view_input
                    .system_to_starfield_rotation
                    .starfield_to_system(direction_starfield)
                else {
                    continue;
                };
                // Subtract and rotate in f64 in the fixed starfield frame; narrow only the unit
                // direction before mapping it to a proxy relative to the system camera.
                let direction = Vec3::new(
                    system_direction.x_m as f32,
                    system_direction.y_m as f32,
                    system_direction.z_m as f32,
                );
                let Some(direction) = direction.try_normalize() else {
                    continue;
                };
                let world_position = camera_position + direction * proxy_depth;
                if let Some(mut input) = synthetic_star_point_input(star, world_position, mapping) {
                    input.linear_intensity *=
                        transmission(&dust_masks, direction_starfield, distance_m);
                    if input.linear_intensity >= settings.minimum_visible_intensity {
                        distant_inputs.push(input);
                    }
                }
            }
        }
        if examined >= settings.maximum_candidates_examined {
            break;
        }
    }
}

fn sol_fixture_point_input(
    fixture: StarfieldFixture,
    view_input: StarfieldViewInput,
    camera_position: Vec3,
    proxy_depth: f32,
    mapping: SyntheticStarPointMapping,
) -> Option<crate::presentation::scene::screen_space_cues::CueRenderInput> {
    if fixture.id != StarfieldFixtureId::Sol {
        return None;
    }
    let distance_m = fixture
        .position_m
        .offset_from(view_input.observer_position_m)
        .length_m()?;
    if distance_m <= 0.0 {
        return None;
    }
    let distance_pc = distance_m / METERS_PER_PARSEC;
    let apparent_magnitude_g = SOL_ABSOLUTE_MAGNITUDE_G + 5.0 * (distance_pc / 10.0).log10();
    let direction = view_input.direction_to(fixture.position_m)?;
    let direction = Vec3::new(
        direction.x_m as f32,
        direction.y_m as f32,
        direction.z_m as f32,
    )
    .try_normalize()?;
    fixture_star_point_input(
        fixture.id,
        camera_position + direction * proxy_depth,
        apparent_magnitude_g,
        SOL_BP_RP_COLOR_INDEX,
        mapping,
    )
}

#[derive(Clone, Copy)]
struct StarfieldDirection {
    x: f64,
    y: f64,
    z: f64,
}

impl StarfieldDirection {
    fn from_offset(offset: StarfieldOffsetM) -> Self {
        Self {
            x: offset.x_m,
            y: offset.y_m,
            z: offset.z_m,
        }
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
}

fn direction_from_observer(
    observer_position_m: StarfieldPositionM,
    source_position_m: StarfieldPositionM,
) -> Option<StarfieldDirection> {
    let offset = source_position_m.offset_from(observer_position_m);
    let distance_m = offset.length_m()?;
    (distance_m > 0.0).then(|| StarfieldDirection {
        x: offset.x_m / distance_m,
        y: offset.y_m / distance_m,
        z: offset.z_m / distance_m,
    })
}

fn direction_cell(direction: StarfieldDirection) -> usize {
    let latitude = direction.z.atan2(direction.x.hypot(direction.y));
    let longitude = direction
        .y
        .atan2(direction.x)
        .rem_euclid(std::f64::consts::TAU);
    let latitude_band = ((latitude.to_degrees() + 90.0) / 10.0)
        .floor()
        .clamp(0.0, (DIRECTION_LATITUDE_BANDS - 1) as f64) as usize;
    let longitude_band = (longitude.to_degrees() / 10.0)
        .floor()
        .min((DIRECTION_LONGITUDE_BANDS - 1) as f64) as usize;
    latitude_band * DIRECTION_LONGITUDE_BANDS + longitude_band
}

fn cell_center(cell_index: usize) -> StarfieldDirection {
    let latitude_band = cell_index / DIRECTION_LONGITUDE_BANDS;
    let longitude_band = cell_index % DIRECTION_LONGITUDE_BANDS;
    let latitude_rad = (-85.0 + latitude_band as f64 * 10.0).to_radians();
    let longitude_rad = (5.0 + longitude_band as f64 * 10.0).to_radians();
    let cos_latitude = latitude_rad.cos();
    StarfieldDirection {
        x: cos_latitude * longitude_rad.cos(),
        y: cos_latitude * longitude_rad.sin(),
        z: latitude_rad.sin(),
    }
}

fn cell_intersects_view(
    cell_index: usize,
    camera_forward: StarfieldDirection,
    minimum_dot: f64,
) -> bool {
    cell_center(cell_index).dot(camera_forward) >= minimum_dot
}

fn view_cone_half_angle(vertical_fov_rad: f32, viewport: UVec2) -> f64 {
    let tangent_half_vertical = f64::from((vertical_fov_rad * 0.5).tan());
    let aspect_ratio = f64::from(viewport.x) / f64::from(viewport.y.max(1));
    (tangent_half_vertical.hypot(tangent_half_vertical * aspect_ratio)).atan()
}

fn perspective_limits(projection: &Projection) -> Option<(f32, f32)> {
    let Projection::Perspective(perspective) = projection else {
        return None;
    };
    (perspective.far.is_finite() && perspective.far > 0.0)
        .then_some((perspective.fov, perspective.far))
}

fn background_proxy_depth(
    far_plane: f32,
    camera_position: Vec3,
    camera_forward: Vec3,
    body_positions: &[Vec3],
    body_radii: &[f32],
) -> Option<f32> {
    if !far_plane.is_finite() || far_plane <= 0.0 {
        return None;
    }
    let maximum_visible_body_front_depth = body_positions
        .iter()
        .copied()
        .zip(body_radii.iter().copied())
        .filter_map(|(position, radius)| {
            let center_depth = (position - camera_position).dot(camera_forward);
            let front_depth = center_depth - radius;
            let back_depth = center_depth + radius;
            (front_depth.is_finite()
                && back_depth.is_finite()
                && radius.is_finite()
                && radius >= 0.0
                && back_depth > 0.0
                && front_depth < far_plane)
                .then_some(front_depth.max(0.0))
        })
        .fold(0.0_f32, f32::max);
    let front_depth = maximum_visible_body_front_depth.max(far_plane * 0.5);
    (front_depth < far_plane).then_some(front_depth + (far_plane - front_depth) * 0.5)
}
