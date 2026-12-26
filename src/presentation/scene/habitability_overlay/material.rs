use super::heatmap::{
    FLUX_MARGIN_FADE_SPAN, MARGIN_ALPHA_MIN, MIN_LOG_FLUX_SPAN, STABILITY_MARGIN_FADE_SPAN,
    green_color, red_color, yellow_color,
};
use super::presentation_mapping::{MAX_LAYOUT_KNOTS, mapped_family_radius};
use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{BodyKind, HabitabilityScreenSettings, OrbitalFamilyScreen, OrbitalPosition};
use bevy::image::Image;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

const HABITABILITY_SHADER_PATH: &str = "shaders/habitability_overlay.wesl";

pub(in crate::presentation::scene) type HabitabilityOverlayMaterial =
    ExtendedMaterial<StandardMaterial, HabitabilityOverlayExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub(in crate::presentation::scene) struct HabitabilityOverlayExtension {
    #[uniform(100)]
    pub(super) params: HabitabilityOverlayUniform,
    #[texture(101, sample_type = "float", filterable = false)]
    pub(super) flux_grid: Handle<Image>,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct HabitabilityOverlayUniform {
    /// Physical grid extent, grid side, and inclusive Earth-equivalent flux bounds.
    pub(super) grid: Vec4,
    /// Stable radius bounds as grid-extent ratios, maximum physical corner radius, and mapped half-width.
    pub(super) stable: Vec4,
    /// Scale blend, adaptive-map flag, and physical-distance conversion in metres per display unit.
    pub(super) mapping: Vec4,
    /// Reference physical distance, reference display distance, power exponent, and mapped grid corner radius.
    pub(super) mapping_curve: Vec4,
    /// Presentation-layout anchors mapping physical orbital radii to display radii.
    pub(super) layout_knots: [Vec4; MAX_LAYOUT_KNOTS],
    /// Minimum log span, flux fade fraction, stability fade multiplier, and minimum margin alpha.
    pub(super) fade: Vec4,
    pub(super) green_weak: Vec4,
    pub(super) green_strong: Vec4,
    pub(super) yellow: Vec4,
    pub(super) red: Vec4,
}

impl HabitabilityOverlayUniform {
    pub(super) fn for_family(
        family: &OrbitalFamilyScreen,
        settings: HabitabilityScreenSettings,
        display_scale: &DisplayScale,
        layout_knots: [Vec4; MAX_LAYOUT_KNOTS],
    ) -> Self {
        let family_range = family.stable_semi_major_axis_range_m;
        let green_weak = green_color(settings.min_mean_flux_earth, settings)
            .expect("validated habitability settings have a finite lower flux bound");
        let green_strong = green_color(green_midpoint(settings), settings)
            .expect("validated habitability settings have a finite flux midpoint");
        let yellow = yellow_color(settings.min_mean_flux_earth, settings)
            .expect("validated habitability settings have a finite lower flux bound");
        let red = red_color(family_range.min, family_range, 1.0)
            .expect("generated habitability families have valid radial bounds");

        let (mapping, mapping_curve, mapped_half_extent) =
            Self::mapping_for_family(family, display_scale, &layout_knots);
        let margin_alpha_min = MARGIN_ALPHA_MIN;

        Self {
            grid: Vec4::new(
                family.grid_half_extent_m as f32,
                f32::from(settings.cells_per_side),
                settings.min_mean_flux_earth as f32,
                settings.max_mean_flux_earth as f32,
            ),
            stable: Vec4::new(
                (family_range.min / family.grid_half_extent_m) as f32,
                (family_range.max / family.grid_half_extent_m) as f32,
                (std::f64::consts::SQRT_2 * family.grid_half_extent_m) as f32,
                mapped_half_extent,
            ),
            mapping,
            mapping_curve,
            layout_knots,
            fade: Vec4::new(
                MIN_LOG_FLUX_SPAN as f32,
                FLUX_MARGIN_FADE_SPAN as f32,
                STABILITY_MARGIN_FADE_SPAN as f32,
                margin_alpha_min,
            ),
            green_weak: Vec4::from_array(green_weak),
            green_strong: Vec4::from_array(green_strong),
            yellow: Vec4::from_array(yellow),
            red: Vec4::from_array(red),
        }
    }

    pub(super) fn mapping_for_family(
        family: &OrbitalFamilyScreen,
        display_scale: &DisplayScale,
        layout_knots: &[Vec4; MAX_LAYOUT_KNOTS],
    ) -> (Vec4, Vec4, f32) {
        let extent_m = family.grid_half_extent_m;
        let (mut mapping, mut mapping_curve) = Self::mapping_parameters(display_scale);
        mapping.w = layout_knots.iter().take_while(|knot| knot.x > 0.0).count() as f32;
        let mapped_half_extent = mapped_family_radius(
            extent_m,
            base_display_radius(extent_m, display_scale),
            layout_knots,
        );
        mapping_curve.w = mapped_family_radius(
            std::f64::consts::SQRT_2 * extent_m,
            base_display_radius(std::f64::consts::SQRT_2 * extent_m, display_scale),
            layout_knots,
        );
        (mapping, mapping_curve, mapped_half_extent)
    }

    fn mapping_parameters(display_scale: &DisplayScale) -> (Vec4, Vec4) {
        let (reference_distance_m, reference_display_distance, exponent, adaptive_map) =
            match display_scale.mode() {
                ScaleMode::Adaptive => (
                    crate::presentation::display_scale::ADAPTIVE_PLANET_ORBIT_REFERENCE_DISTANCE_M,
                    crate::presentation::display_scale::ADAPTIVE_PLANET_ORBIT_REFERENCE_DISPLAY_DISTANCE,
                    crate::presentation::display_scale::ADAPTIVE_PLANET_ORBIT_EXPONENT,
                    1.0,
                ),
                ScaleMode::Presentation | ScaleMode::Physical => (
                    crate::presentation::display_scale::PLANET_ORBIT_REFERENCE_DISTANCE_M,
                    crate::presentation::display_scale::PLANET_ORBIT_LOG_SCALE,
                    0.0,
                    0.0,
                ),
            };
        (
            Vec4::new(
                display_scale.blend(),
                adaptive_map,
                DisplayScale::METERS_PER_DISPLAY_UNIT as f32,
                0.0,
            ),
            Vec4::new(
                reference_distance_m as f32,
                reference_display_distance as f32,
                exponent as f32,
                0.0,
            ),
        )
    }

    pub(super) fn update_mapping(
        &mut self,
        mapping: Vec4,
        mapping_curve: Vec4,
        mapped_half_extent: f32,
        layout_knots: [Vec4; MAX_LAYOUT_KNOTS],
    ) {
        self.mapping = mapping;
        self.mapping_curve = mapping_curve;
        self.stable.w = mapped_half_extent;
        self.layout_knots = layout_knots;
    }
}

fn base_display_radius(radius_m: f64, display_scale: &DisplayScale) -> f32 {
    display_scale
        .map_orbital_offset_blended(
            OrbitalPosition {
                x_m: radius_m,
                y_m: 0.0,
                z_m: 0.0,
            },
            BodyKind::RockyPlanet,
            0.0,
            0.0,
            display_scale.blend(),
        )
        .length()
}

fn green_midpoint(settings: HabitabilityScreenSettings) -> f64 {
    ((1.0 + settings.min_mean_flux_earth) * (1.0 + settings.max_mean_flux_earth)).sqrt() - 1.0
}

pub(super) fn material_for_family(
    family: &OrbitalFamilyScreen,
    settings: HabitabilityScreenSettings,
    display_scale: &DisplayScale,
    flux_grid: Handle<Image>,
    layout_knots: [Vec4; MAX_LAYOUT_KNOTS],
) -> HabitabilityOverlayMaterial {
    HabitabilityOverlayMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            cull_mode: None,
            unlit: true,
            ..default()
        },
        extension: HabitabilityOverlayExtension {
            params: HabitabilityOverlayUniform::for_family(
                family,
                settings,
                display_scale,
                layout_knots,
            ),
            flux_grid,
        },
    }
}

impl MaterialExtension for HabitabilityOverlayExtension {
    fn fragment_shader() -> ShaderRef {
        HABITABILITY_SHADER_PATH.into()
    }

    fn alpha_mode() -> Option<AlphaMode> {
        Some(AlphaMode::Blend)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}
