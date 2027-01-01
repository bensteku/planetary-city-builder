use bevy::prelude::*;

use crate::universe::BodyKind;

/// Semantic color palette following I1's warm rust/obsidian, amber-orange accent,
/// and crisp green active-state visual grammar.
#[derive(Resource, Clone, Copy, Debug)]
pub(crate) struct UiPalette {
    /// Primary translucent panel fill (deep obsidian-umber).
    pub(crate) surface_primary: Color,
    /// Slightly lighter elevated card fill.
    pub(crate) surface_elevated: Color,
    /// Recessed control/slot fill.
    pub(crate) surface_recessed: Color,
    /// Hover surface tint for interactive controls.
    pub(crate) surface_hover: Color,
    /// Pressed surface tint for interactive controls.
    pub(crate) surface_pressed: Color,
    /// Subtle hairline border for idle controls & dividers.
    pub(crate) border_subtle: Color,
    /// Emphasized amber border for hover/focus controls.
    pub(crate) border_accent: Color,
    /// Primary warm amber-orange UI accent.
    pub(crate) accent_orange: Color,
    /// Soft amber tint for warm badges and tags.
    pub(crate) accent_orange_surface: Color,
    /// Crisp telemetry green indicating active / enabled states.
    pub(crate) active_green: Color,
    /// Subtle emerald-tint fill for active toggle badges and selected rows.
    pub(crate) active_green_surface: Color,
    /// Subtle emerald border for active controls.
    pub(crate) active_green_border: Color,
    /// High-contrast warm ivory text for primary readings and headings.
    pub(crate) text_primary: Color,
    /// Muted warm sandstone text for labels and metadata.
    pub(crate) text_secondary: Color,
    /// Subtle bronze text for hints and keyboard shortcuts.
    pub(crate) text_muted: Color,
    /// Soft warning amber for paused/attention indicators.
    pub(crate) warning_amber: Color,
}

impl Default for UiPalette {
    fn default() -> Self {
        Self {
            surface_primary: Color::srgba(0.055, 0.032, 0.026, 0.86),
            surface_elevated: Color::srgba(0.088, 0.050, 0.039, 0.90),
            surface_recessed: Color::srgba(0.032, 0.018, 0.015, 0.82),
            surface_hover: Color::srgba(0.18, 0.092, 0.052, 0.90),
            surface_pressed: Color::srgba(0.26, 0.125, 0.060, 0.94),
            border_subtle: Color::srgba(0.88, 0.44, 0.18, 0.24),
            border_accent: Color::srgba(0.96, 0.50, 0.20, 0.72),
            accent_orange: Color::srgb(0.95, 0.47, 0.17),
            accent_orange_surface: Color::srgba(0.24, 0.095, 0.035, 0.78),
            active_green: Color::srgb(0.45, 0.87, 0.39),
            active_green_surface: Color::srgba(0.075, 0.20, 0.085, 0.82),
            active_green_border: Color::srgba(0.42, 0.82, 0.36, 0.65),
            text_primary: Color::srgb(0.96, 0.92, 0.86),
            text_secondary: Color::srgb(0.70, 0.60, 0.50),
            text_muted: Color::srgb(0.49, 0.41, 0.35),
            warning_amber: Color::srgb(0.96, 0.70, 0.24),
        }
    }
}

pub(crate) const HUD_MARGIN_PX: f32 = 14.0;
pub(crate) const TOP_BAR_HEIGHT_PX: f32 = 44.0;
pub(crate) const BOTTOM_DOCK_HEIGHT_PX: f32 = 46.0;
pub(crate) const DRAWER_WIDTH_PX: f32 = 276.0;
pub(crate) const INSPECTOR_WIDTH_PX: f32 = 308.0;

pub(crate) const Z_NAME_INDICATORS: i32 = 2;
pub(crate) const Z_PANELS: i32 = 8;
pub(crate) const Z_HUD_BARS: i32 = 12;
pub(crate) const Z_MODAL: i32 = 20;

pub(crate) fn body_kind_color(kind: BodyKind) -> Color {
    match kind {
        BodyKind::Star => Color::srgb(0.99, 0.78, 0.36),
        BodyKind::BrownDwarf => Color::srgb(0.80, 0.36, 0.24),
        BodyKind::WhiteDwarf => Color::srgb(0.80, 0.90, 1.0),
        BodyKind::NeutronStar => Color::srgb(0.55, 0.84, 1.0),
        BodyKind::BlackHole => Color::srgb(0.86, 0.46, 0.98),
        BodyKind::RockyPlanet => Color::srgb(0.85, 0.54, 0.34),
        BodyKind::GasGiant => Color::srgb(0.44, 0.74, 0.92),
        BodyKind::RockyMoon => Color::srgb(0.68, 0.64, 0.58),
        BodyKind::IcyMoon => Color::srgb(0.68, 0.86, 0.94),
        BodyKind::MinorMoon => Color::srgb(0.54, 0.50, 0.46),
    }
}

pub(crate) fn body_kind_display_label(kind: BodyKind) -> &'static str {
    match kind {
        BodyKind::Star => "STAR",
        BodyKind::BrownDwarf => "BROWN DWARF",
        BodyKind::WhiteDwarf => "WHITE DWARF",
        BodyKind::NeutronStar => "NEUTRON STAR",
        BodyKind::BlackHole => "BLACK HOLE",
        BodyKind::RockyPlanet => "ROCKY PLANET",
        BodyKind::GasGiant => "GAS GIANT",
        BodyKind::RockyMoon => "ROCKY MOON",
        BodyKind::IcyMoon => "ICY MOON",
        BodyKind::MinorMoon => "MINOR MOON",
    }
}

pub(crate) fn color_to_linear_vec4(color: Color) -> Vec4 {
    let linear = color.to_linear();
    Vec4::new(linear.red, linear.green, linear.blue, linear.alpha)
}
