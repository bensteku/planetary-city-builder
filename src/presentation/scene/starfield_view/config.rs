use std::{fmt, sync::Arc};

use super::candidates::StarfieldDirectionIndex;
use crate::{
    presentation::scene::{
        screen_space_cues::{SyntheticStarPointMapping, synthetic_star_linear_intensity},
        starfield_dust::{DustCloudMask, masks_for_view},
    },
    starfield::{
        GeneratedStarfield, StarfieldFixture, StarfieldFixtureId, StarfieldFrameError,
        StarfieldGenerationSettings, StarfieldOriginPlacement, StarfieldSettingsError,
        StarfieldViewInput, SyntheticBackgroundStar,
    },
};
use bevy::prelude::*;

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

    pub(in crate::presentation::scene) fn point_mapping(self) -> SyntheticStarPointMapping {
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
    pub(super) synthetic_stars: Arc<[SyntheticBackgroundStar]>,
    pub(super) sol_fixture: StarfieldFixture,
    fixtures: Arc<[StarfieldFixture]>,
    pub(super) view_input: StarfieldViewInput,
    pub(super) direction_index: Arc<StarfieldDirectionIndex>,
    pub(super) settings: StarfieldPresentationSettings,
    population_seed: u64,
    generator_version: u32,
    generation_settings: StarfieldGenerationSettings,
    origin_placement: StarfieldOriginPlacement,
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
        let population_seed = generated.seed;
        let generator_version = generated.generator_version;
        let generation_settings = generated.settings;
        let origin_placement = generated.origin_placement;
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
            population_seed,
            generator_version,
            generation_settings,
            origin_placement,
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

    pub(in crate::presentation::scene) const fn view_input(&self) -> StarfieldViewInput {
        self.view_input
    }

    pub(super) fn shares_star_population(&self, other: &Self) -> bool {
        self.population_seed == other.population_seed
            && self.generator_version == other.generator_version
            && self.generation_settings == other.generation_settings
            && self.origin_placement == other.origin_placement
    }

    pub(in crate::presentation::scene) fn milky_way_layer_input(
        &self,
        view_input: StarfieldViewInput,
    ) -> (StarfieldViewInput, f32) {
        (view_input, self.settings.milky_way_intensity_scale)
    }

    pub(in crate::presentation::scene) fn fixture_for_view_at(
        &self,
        fixture_id: StarfieldFixtureId,
        view_input: StarfieldViewInput,
    ) -> Option<(StarfieldViewInput, StarfieldFixture)> {
        self.fixtures
            .iter()
            .copied()
            .find(|fixture| fixture.id == fixture_id)
            .map(|fixture| (view_input, fixture))
    }

    pub(in crate::presentation::scene) fn dust_cloud_masks(&self) -> [Option<DustCloudMask>; 2] {
        masks_for_view(&self.fixtures, self.view_input)
    }

    pub(in crate::presentation::scene) fn dust_cloud_masks_at(
        &self,
        view_input: StarfieldViewInput,
    ) -> [Option<DustCloudMask>; 2] {
        masks_for_view(&self.fixtures, view_input)
    }

    pub(in crate::presentation::scene) fn presentation_settings(
        &self,
    ) -> StarfieldPresentationSettings {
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
