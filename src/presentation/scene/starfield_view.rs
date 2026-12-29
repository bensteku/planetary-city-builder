use std::{fmt, sync::Arc};

use crate::{
    presentation::scene::{
        screen_space_cues::{
            DistantCueInputs, SyntheticStarPointMapping, fixture_star_point_input,
            synthetic_star_linear_intensity, synthetic_star_point_input,
        },
        star_clusters::append_cluster_point_sources,
        starfield_dust::{DustCloudMask, masks_for_view, transmission},
        state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
    },
    starfield::{
        GeneratedStarfield, StarfieldFixture, StarfieldFixtureId, StarfieldFrameError,
        StarfieldOffsetM, StarfieldPositionM, StarfieldSettingsError, StarfieldViewInput,
        SyntheticBackgroundStar,
    },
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

/// Provisional point appearance and per-frame work budgets for the current-view background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarfieldPresentationSettings {
    /// Gaia G magnitude mapped to `intensity_at_reference` before the presentation lift.
    pub reference_magnitude_g: f64,
    /// Unitless linear cue intensity at the reference magnitude.
    pub intensity_at_reference: f32,
    /// Upper bound for unitless linear cue intensity after magnitude mapping.
    pub maximum_intensity: f32,
    /// Unitless minimum linear intensity retained in the runtime starfield cache.
    pub minimum_visible_intensity: f32,
    /// Unitless multiplier for the fitted diffuse Milky Way emission layer.
    pub milky_way_intensity_scale: f32,
    /// Presentation brightness-pixel proxy where the background gain reaches one half.
    pub exposure_reference_pressure: f32,
    /// Real-time seconds for the background gain to move most of the way to its target.
    pub exposure_adaptation_seconds: f32,
    /// Gains below this unitless threshold cull the distant starfield completely.
    pub exposure_minimum_gain: f32,
    pub point_diameter_px: f32,
    pub maximum_candidates_examined: usize,
    pub maximum_rendered_cues: usize,
}

impl StarfieldPresentationSettings {
    fn validate(self) -> bool {
        self.reference_magnitude_g.is_finite()
            && self.intensity_at_reference.is_finite()
            && self.intensity_at_reference > 0.0
            && self.maximum_intensity.is_finite()
            && self.maximum_intensity > 0.0
            && self.minimum_visible_intensity.is_finite()
            && self.minimum_visible_intensity > 0.0
            && self.minimum_visible_intensity <= self.maximum_intensity
            && self.milky_way_intensity_scale.is_finite()
            && self.milky_way_intensity_scale >= 0.0
            && self.milky_way_intensity_scale <= 100.0
            && self.exposure_reference_pressure.is_finite()
            && self.exposure_reference_pressure > 0.0
            && self.exposure_adaptation_seconds.is_finite()
            && self.exposure_adaptation_seconds > 0.0
            && self.exposure_adaptation_seconds <= 60.0
            && self.exposure_minimum_gain.is_finite()
            && self.exposure_minimum_gain > 0.0
            && self.exposure_minimum_gain < 1.0
            && self.point_diameter_px.is_finite()
            && self.point_diameter_px > 0.0
            && self.maximum_candidates_examined > 0
            && self.maximum_rendered_cues > 0
    }

    fn point_mapping(self) -> SyntheticStarPointMapping {
        SyntheticStarPointMapping {
            reference_magnitude_g: self.reference_magnitude_g,
            intensity_at_reference: self.intensity_at_reference,
            maximum_intensity: self.maximum_intensity,
            diameter_px: self.point_diameter_px,
        }
    }
}

/// Static visible starfield records plus the active-system view and bounded cue settings.
#[derive(Clone, Resource)]
pub struct StarfieldViewConfig {
    synthetic_stars: Arc<[SyntheticBackgroundStar]>,
    sol_fixture: StarfieldFixture,
    fixtures: Arc<[StarfieldFixture]>,
    view_input: StarfieldViewInput,
    direction_index: Arc<StarfieldDirectionIndex>,
    settings: StarfieldPresentationSettings,
}

impl StarfieldViewConfig {
    pub fn new(
        generated: GeneratedStarfield,
        view_input: StarfieldViewInput,
        settings: StarfieldPresentationSettings,
    ) -> Result<Self, StarfieldViewConfigError> {
        generated
            .validate()
            .map_err(StarfieldViewConfigError::InvalidGeneratedStarfield)?;
        view_input
            .validate()
            .map_err(StarfieldViewConfigError::InvalidViewInput)?;
        if !settings.validate() {
            return Err(StarfieldViewConfigError::InvalidPresentationSettings);
        }
        let sol_fixture = generated
            .fixtures
            .iter()
            .copied()
            .find(|fixture| fixture.id == StarfieldFixtureId::Sol)
            .expect("a valid generated starfield contains its Sol fixture");
        let fixtures: Arc<[StarfieldFixture]> = generated.fixtures.into();
        let mapping = settings.point_mapping();
        let synthetic_stars: Arc<[SyntheticBackgroundStar]> = generated
            .synthetic_stars
            .into_iter()
            .filter(|star| {
                synthetic_star_linear_intensity(star.apparent_magnitude_g, mapping)
                    .is_some_and(|intensity| intensity >= settings.minimum_visible_intensity)
            })
            .collect::<Vec<_>>()
            .into();
        let direction_index =
            Arc::new(StarfieldDirectionIndex::build(&synthetic_stars, view_input));
        Ok(Self {
            synthetic_stars,
            sol_fixture,
            fixtures,
            view_input,
            direction_index,
            settings,
        })
    }

    /// Replace the observer position/orientation when a future active-system change occurs.
    /// Rebuild cost is linear in the generated population and only applies when this input changes.
    pub fn set_view_input(
        &mut self,
        view_input: StarfieldViewInput,
    ) -> Result<(), StarfieldViewConfigError> {
        view_input
            .validate()
            .map_err(StarfieldViewConfigError::InvalidViewInput)?;
        if self.view_input != view_input {
            self.direction_index = Arc::new(StarfieldDirectionIndex::build(
                &self.synthetic_stars,
                view_input,
            ));
            self.view_input = view_input;
        }
        Ok(())
    }

    pub(super) fn milky_way_layer_input(&self) -> (StarfieldViewInput, f32) {
        (self.view_input, self.settings.milky_way_intensity_scale)
    }

    pub(super) fn fixture_for_view(
        &self,
        fixture_id: StarfieldFixtureId,
    ) -> Option<(StarfieldViewInput, StarfieldFixture)> {
        self.fixtures
            .iter()
            .copied()
            .find(|fixture| fixture.id == fixture_id)
            .map(|fixture| (self.view_input, fixture))
    }

    pub(super) fn dust_cloud_masks(&self) -> [Option<DustCloudMask>; 2] {
        masks_for_view(&self.fixtures, self.view_input)
    }

    pub(super) fn presentation_settings(&self) -> StarfieldPresentationSettings {
        self.settings
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StarfieldViewConfigError {
    InvalidGeneratedStarfield(StarfieldSettingsError),
    InvalidViewInput(StarfieldFrameError),
    InvalidPresentationSettings,
}

impl fmt::Display for StarfieldViewConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeneratedStarfield(error) => write!(formatter, "{error}"),
            Self::InvalidViewInput(error) => write!(formatter, "{error}"),
            Self::InvalidPresentationSettings => formatter.write_str(
                "starfield mapping, layer intensity, exposure settings, visibility threshold, and candidate/render budgets must be finite and within supported ranges",
            ),
        }
    }
}

impl std::error::Error for StarfieldViewConfigError {}

struct StarfieldDirectionIndex {
    cells: Vec<Vec<usize>>,
}

impl StarfieldDirectionIndex {
    fn build(synthetic_stars: &[SyntheticBackgroundStar], view_input: StarfieldViewInput) -> Self {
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

pub(super) fn update_distant_starfield_candidates(
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    presentation: Res<PresentationState>,
    starfield_view: Option<Res<StarfieldViewConfig>>,
    mut distant_inputs: ResMut<DistantCueInputs>,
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
    distant_inputs.begin_frame(
        settings.maximum_candidates_examined,
        settings.maximum_rendered_cues,
    );
    let camera_forward_starfield = starfield_view
        .view_input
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
    let dust_masks = starfield_view.dust_cloud_masks();
    let mut examined = 0;
    if let Some(input) = sol_fixture_point_input(
        starfield_view.sol_fixture,
        starfield_view.view_input,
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
        camera_position,
        proxy_depth,
        mapping,
        &dust_masks,
        &mut distant_inputs,
    );

    'cells: for (cell_index, candidates) in starfield_view.direction_index.cells.iter().enumerate()
    {
        if !cell_intersects_view(cell_index, camera_forward_starfield, minimum_dot) {
            continue;
        }
        for &star_index in candidates {
            if examined >= settings.maximum_candidates_examined {
                break 'cells;
            }
            examined += 1;
            let star = starfield_view.synthetic_stars[star_index];
            let source_offset = star
                .position_m
                .offset_from(starfield_view.view_input.observer_position_m);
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
            let Some(system_direction) = starfield_view
                .view_input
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
