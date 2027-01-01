use super::{
    appearance::presentation_illumination_luminosity_w,
    interstellar_view::InterstellarViewState,
    navigation::vertical_fov,
    screen_space_cues::stellar_point_cue_intensity,
    starfield_view::{StarfieldPresentationSettings, StarfieldViewConfig},
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
    stellar_eclipse::{EclipseDisk, disk_visible_fraction},
    unresolved_visibility::estimate_reflected_pixel_flux,
};
use crate::universe::BodyRecord;
use bevy::prelude::*;

const OCCLUSION_GRID_CELL_PX: f32 = 32.0;

#[derive(Resource)]
pub(in crate::presentation) struct StarfieldExposureState {
    pub(in crate::presentation) enabled: bool,
    pub(in crate::presentation) gain: f32,
    pub(in crate::presentation) target_gain: f32,
    // Keep the source endpoint available throughout a system visit and its return transition.
    interstellar_target_gain: f32,
    pub(in crate::presentation) pressure: f32,
    pub(in crate::presentation) visible_sources: usize,
    pub(in crate::presentation) background_cues_rendered: usize,
    pub(in crate::presentation) reference_pressure: f32,
    pub(in crate::presentation) adaptation_seconds: f32,
    pub(in crate::presentation) minimum_gain: f32,
    pub(in crate::presentation) minimum_visible_intensity: f32,
}

impl Default for StarfieldExposureState {
    fn default() -> Self {
        Self {
            enabled: false,
            gain: 1.0,
            target_gain: 1.0,
            interstellar_target_gain: 1.0,
            pressure: 0.0,
            visible_sources: 0,
            background_cues_rendered: 0,
            reference_pressure: 8192.0,
            adaptation_seconds: 0.65,
            minimum_gain: 0.002,
            minimum_visible_intensity: 0.01,
        }
    }
}

/// Stores a background material's original linear tint so frame updates never compound scaling.
#[derive(Component, Clone, Copy)]
pub(super) struct StarfieldBackgroundMaterialBase(LinearRgba);

impl StarfieldBackgroundMaterialBase {
    pub(super) fn new(color: Color) -> Self {
        Self(color.to_linear())
    }
}

#[derive(Clone, Copy)]
struct ForegroundDisk {
    center_px: Vec2,
    depth: f32,
    radius_px: f32,
}

#[derive(Default)]
pub(super) struct ExposureScratch {
    foreground_disks: Vec<ForegroundDisk>,
    body_disk_indices: Vec<usize>,
    occlusion_grid: Vec<Vec<usize>>,
    grid_columns: usize,
    grid_rows: usize,
    seen_marks: Vec<u32>,
    occlusion_epoch: u32,
    blockers: Vec<EclipseDisk>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update_starfield_exposure_system(
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    time: Res<Time<Real>>,
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    body_records: Query<&BodyRecord>,
    starfield_view: Option<Res<StarfieldViewConfig>>,
    mut state: ResMut<StarfieldExposureState>,
    mut scratch: Local<ExposureScratch>,
) {
    let settings = starfield_view
        .as_ref()
        .map(|view| view.presentation_settings());
    let (camera, camera_global_transform, projection) = *camera;
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let tangent_half_fov = (vertical_fov(projection) * 0.5).tan();
    if viewport.x == 0
        || viewport.y == 0
        || !tangent_half_fov.is_finite()
        || tangent_half_fov <= 0.0
    {
        *state = StarfieldExposureState::default();
        return;
    }
    let camera_transform = camera_global_transform.compute_transform();
    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let camera_to_world = Mat4::from(camera_transform.compute_affine().inverse());
    let clip_from_world = camera.clip_from_view() * camera_to_world;
    update_starfield_exposure(
        time.delta_secs(),
        settings,
        &presentation,
        &view_state,
        &body_records,
        camera_position,
        camera_forward,
        clip_from_world,
        viewport,
        tangent_half_fov,
        &mut state,
        &mut scratch,
    );
}

#[allow(clippy::too_many_arguments)]
fn update_starfield_exposure(
    delta_seconds: f32,
    settings: Option<StarfieldPresentationSettings>,
    presentation: &PresentationState,
    view_state: &InterstellarViewState,
    body_records: &Query<&BodyRecord>,
    camera_position: Vec3,
    camera_forward: Vec3,
    clip_from_world: Mat4,
    viewport: UVec2,
    tangent_half_fov: f32,
    state: &mut StarfieldExposureState,
    scratch: &mut ExposureScratch,
) {
    let Some(settings) = settings else {
        *state = StarfieldExposureState::default();
        return;
    };
    state.enabled = true;
    state.reference_pressure = settings.exposure_reference_pressure;
    state.adaptation_seconds = settings.exposure_adaptation_seconds;
    state.minimum_gain = settings.exposure_minimum_gain;
    state.minimum_visible_intensity = settings.minimum_visible_intensity;

    scratch.foreground_disks.clear();
    scratch
        .body_disk_indices
        .resize(presentation.bodies.len(), usize::MAX);
    scratch.body_disk_indices.fill(usize::MAX);
    scratch.blockers.clear();
    for (body_index, body) in presentation.bodies.iter().enumerate() {
        let Some(&center) = presentation.display_positions.get(body_index) else {
            continue;
        };
        let depth = (center - camera_position).dot(camera_forward);
        if !depth.is_finite() || depth <= 0.0 {
            continue;
        }
        let clip_center = clip_from_world * center.extend(1.0);
        if !clip_center.is_finite()
            || clip_center.w <= 0.0
            || clip_center.z < 0.0
            || clip_center.z > clip_center.w
        {
            continue;
        }
        let center_px = clip_to_screen(clip_center, viewport);
        if !center_px.is_finite() {
            continue;
        }

        let body_radius_px = body.projected_diameter_px.max(0.0) * 0.5;
        let disk_radius_px = body
            .accretion_disk
            .as_ref()
            .map(|disk| {
                display_radius_to_pixels(
                    disk.outer_radius_display_units,
                    depth,
                    viewport.y,
                    tangent_half_fov,
                )
            })
            .unwrap_or(0.0);
        let radius_px = body_radius_px.max(disk_radius_px).max(0.5);
        if radius_px.is_finite() && radius_px > 0.0 {
            scratch.body_disk_indices[body_index] = scratch.foreground_disks.len();
            scratch.foreground_disks.push(ForegroundDisk {
                center_px,
                depth,
                radius_px,
            });
        }
    }
    rebuild_occlusion_grid(scratch, viewport);

    let mut pressure = 0.0_f64;
    let mut visible_sources = 0;
    for (body_index, body) in presentation.bodies.iter().enumerate() {
        let Some(disk_index) = scratch.body_disk_indices.get(body_index).copied() else {
            continue;
        };
        if disk_index == usize::MAX {
            continue;
        }
        let disk = scratch.foreground_disks[disk_index];
        let viewport_fraction = viewport_visible_fraction(disk.center_px, disk.radius_px, viewport);
        if viewport_fraction <= 0.0 {
            continue;
        }
        let visible_fraction = visible_fraction_from_camera(disk_index, viewport, scratch);
        if visible_fraction <= 0.0 {
            continue;
        }

        let contribution = if body.kind.is_system_center() {
            let Ok(record) = body_records.get(body.domain_entity) else {
                continue;
            };
            let Some(luminosity_w) = presentation_illumination_luminosity_w(record) else {
                continue;
            };
            let Some(&center) = presentation.display_positions.get(body_index) else {
                continue;
            };
            let distance = camera_position.distance(center);
            let intensity = stellar_point_cue_intensity(luminosity_w, distance);
            if intensity <= 0.0 {
                continue;
            }
            let disk_area_px = std::f32::consts::PI * disk.radius_px.powi(2);
            let point_weight = body.stellar_point_cue_weight.clamp(0.0, 1.0);
            let mesh_weight = 1.0 - point_weight;
            f64::from(intensity * visible_fraction * viewport_fraction)
                * (f64::from(point_weight) + f64::from(mesh_weight * disk_area_px.max(1.0)))
        } else {
            let flux = estimate_reflected_pixel_flux(
                body_index,
                body.projected_diameter_px,
                camera_position,
                presentation,
                body_records,
            );
            f64::from(flux * visible_fraction * viewport_fraction)
        };
        if contribution.is_finite() && contribution > 0.0 {
            pressure += contribution;
            visible_sources += 1;
        }
    }

    state.pressure = pressure.clamp(0.0, 1.0e12) as f32;
    state.visible_sources = visible_sources;
    let mut measured_target_gain = 1.0 / (1.0 + state.pressure / state.reference_pressure);
    if measured_target_gain < state.minimum_gain {
        measured_target_gain = 0.0;
    }
    let target_gain = if view_state.is_interstellar() {
        state.interstellar_target_gain = measured_target_gain;
        measured_target_gain
    } else if view_state.transition_reveal_progress().is_some() {
        let system_weight = view_state.system_size_transition_weight();
        state.interstellar_target_gain
            + (measured_target_gain - state.interstellar_target_gain) * system_weight
    } else {
        measured_target_gain
    };
    state.target_gain = target_gain;
    let delta_seconds = delta_seconds.max(0.0);
    let blend = if delta_seconds > 0.0 {
        1.0 - (-delta_seconds / state.adaptation_seconds).exp()
    } else {
        0.0
    };
    state.gain += (state.target_gain - state.gain) * blend;
    if state.gain < state.minimum_gain {
        state.gain = 0.0;
    }
}

pub(super) fn apply_background_exposure(
    state: Res<StarfieldExposureState>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    layers: Query<(
        &MeshMaterial3d<StandardMaterial>,
        &StarfieldBackgroundMaterialBase,
    )>,
) {
    let gain = state.gain.clamp(0.0, 1.0);
    for (handle, base) in &layers {
        let Some(mut material) = materials.get_mut(&handle.0) else {
            continue;
        };
        material.base_color = Color::linear_rgba(
            base.0.red * gain,
            base.0.green * gain,
            base.0.blue * gain,
            base.0.alpha,
        );
    }
}

fn rebuild_occlusion_grid(scratch: &mut ExposureScratch, viewport: UVec2) {
    scratch.grid_columns = (viewport.x as f32 / OCCLUSION_GRID_CELL_PX).ceil() as usize;
    scratch.grid_rows = (viewport.y as f32 / OCCLUSION_GRID_CELL_PX).ceil() as usize;
    let cell_count = scratch.grid_columns * scratch.grid_rows;
    scratch.occlusion_grid.resize_with(cell_count, Vec::new);
    for cell in scratch.occlusion_grid.iter_mut().take(cell_count) {
        cell.clear();
    }
    scratch.seen_marks.resize(scratch.foreground_disks.len(), 0);

    for (disk_index, disk) in scratch.foreground_disks.iter().enumerate() {
        let Some((first_column, first_row, last_column, last_row)) = grid_cell_bounds(
            disk.center_px,
            disk.radius_px,
            viewport,
            scratch.grid_columns,
            scratch.grid_rows,
        ) else {
            continue;
        };
        for row in first_row..=last_row {
            for column in first_column..=last_column {
                scratch.occlusion_grid[row * scratch.grid_columns + column].push(disk_index);
            }
        }
    }
}

fn visible_fraction_from_camera(
    source_index: usize,
    viewport: UVec2,
    scratch: &mut ExposureScratch,
) -> f32 {
    let source = scratch.foreground_disks[source_index];
    scratch.occlusion_epoch = scratch.occlusion_epoch.wrapping_add(1);
    if scratch.occlusion_epoch == 0 {
        scratch.seen_marks.fill(0);
        scratch.occlusion_epoch = 1;
    }
    let epoch = scratch.occlusion_epoch;
    scratch.blockers.clear();
    let source_radius = f64::from(source.radius_px.max(0.5));
    let Some((first_column, first_row, last_column, last_row)) = grid_cell_bounds(
        source.center_px,
        source.radius_px,
        viewport,
        scratch.grid_columns,
        scratch.grid_rows,
    ) else {
        return 0.0;
    };
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            let cell_index = row * scratch.grid_columns + column;
            for candidate_index in scratch.occlusion_grid[cell_index].iter().copied() {
                if candidate_index == source_index || scratch.seen_marks[candidate_index] == epoch {
                    continue;
                }
                scratch.seen_marks[candidate_index] = epoch;
                let blocker = scratch.foreground_disks[candidate_index];
                if blocker.depth >= source.depth {
                    continue;
                }
                let center = blocker.center_px - source.center_px;
                let separation = center.length();
                if !separation.is_finite() || separation >= source_radius as f32 + blocker.radius_px
                {
                    continue;
                }
                scratch.blockers.push(EclipseDisk {
                    center: bevy::math::DVec2::new(f64::from(center.x), f64::from(center.y)),
                    radius: f64::from(blocker.radius_px),
                });
            }
        }
    }
    if scratch.blockers.is_empty() {
        return 1.0;
    }
    if scratch.blockers.len() <= 2 {
        return disk_visible_fraction(source_radius, &scratch.blockers).clamp(0.0, 1.0) as f32;
    }

    let mut visible_points = 0;
    let mut total_points = 1;
    if scratch
        .blockers
        .iter()
        .all(|blocker| blocker.center.length_squared() > blocker.radius.powi(2))
    {
        visible_points += 1;
    }
    for radial_fraction in [0.45_f64, 0.82] {
        for angle_index in 0..16 {
            total_points += 1;
            let angle = std::f64::consts::TAU * f64::from(angle_index) / 16.0;
            let point = bevy::math::DVec2::new(angle.cos(), angle.sin())
                * (source_radius * radial_fraction);
            if scratch
                .blockers
                .iter()
                .all(|blocker| point.distance_squared(blocker.center) > blocker.radius.powi(2))
            {
                visible_points += 1;
            }
        }
    }
    visible_points as f32 / total_points as f32
}

fn grid_cell_bounds(
    center: Vec2,
    radius: f32,
    viewport: UVec2,
    columns: usize,
    rows: usize,
) -> Option<(usize, usize, usize, usize)> {
    let left = (center.x - radius).max(0.0);
    let top = (center.y - radius).max(0.0);
    let right = (center.x + radius).min(viewport.x as f32);
    let bottom = (center.y + radius).min(viewport.y as f32);
    if right < left || bottom < top || columns == 0 || rows == 0 {
        return None;
    }
    let column = |x: f32| ((x / OCCLUSION_GRID_CELL_PX).floor() as usize).min(columns - 1);
    let row = |y: f32| ((y / OCCLUSION_GRID_CELL_PX).floor() as usize).min(rows - 1);
    Some((column(left), row(top), column(right), row(bottom)))
}

fn display_radius_to_pixels(
    radius: f32,
    depth: f32,
    viewport_height: u32,
    tangent_half_fov: f32,
) -> f32 {
    if !radius.is_finite() || radius <= 0.0 || !depth.is_finite() || depth <= 0.0 {
        return 0.0;
    }
    // Both values are camera-space display units; their ratio maps through vertical FOV to pixels.
    radius / depth * viewport_height as f32 / (2.0 * tangent_half_fov)
}

fn viewport_visible_fraction(center: Vec2, radius: f32, viewport: UVec2) -> f32 {
    if center.x + radius <= 0.0
        || center.y + radius <= 0.0
        || center.x - radius >= viewport.x as f32
        || center.y - radius >= viewport.y as f32
    {
        return 0.0;
    }
    if center.x - radius >= 0.0
        && center.y - radius >= 0.0
        && center.x + radius <= viewport.x as f32
        && center.y + radius <= viewport.y as f32
    {
        return 1.0;
    }

    let mut visible_points = 0;
    let mut total_points = 1;
    if center.x >= 0.0
        && center.x <= viewport.x as f32
        && center.y >= 0.0
        && center.y <= viewport.y as f32
    {
        visible_points += 1;
    }
    for angle_index in 0..32 {
        total_points += 1;
        let angle = std::f32::consts::TAU * angle_index as f32 / 32.0;
        let point = center + Vec2::new(angle.cos(), angle.sin()) * radius * 0.75;
        if point.x >= 0.0
            && point.x <= viewport.x as f32
            && point.y >= 0.0
            && point.y <= viewport.y as f32
        {
            visible_points += 1;
        }
    }
    visible_points as f32 / total_points as f32
}

fn clip_to_screen(clip_position: Vec4, viewport: UVec2) -> Vec2 {
    let ndc = clip_position.truncate().truncate() / clip_position.w;
    Vec2::new(
        (ndc.x * 0.5 + 0.5) * viewport.x as f32,
        (0.5 - ndc.y * 0.5) * viewport.y as f32,
    )
}
