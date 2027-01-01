use bevy::{
    asset::Asset, prelude::Vec4, reflect::TypePath, render::render_resource::AsBindGroup,
    shader::ShaderRef, ui_render::prelude::UiMaterial,
};

use super::theme::{UiPalette, color_to_linear_vec4};

const PANEL_SURFACE_SHADER: &str = "shaders/i1_bottom_bar.wesl";

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PanelSurfaceMaterial {
    #[uniform(0)]
    surface_color: Vec4,
    #[uniform(1)]
    accent_color: Vec4,
    #[uniform(2)]
    active_color: Vec4,
    /// `x`: corner chamfer px, `y`: opacity, `z`: active top bar weight, `w`: sheen strength.
    #[uniform(3)]
    params: Vec4,
}

impl Default for PanelSurfaceMaterial {
    fn default() -> Self {
        Self::hud_pill(&UiPalette::default())
    }
}

impl PanelSurfaceMaterial {
    pub(crate) fn hud_pill(palette: &UiPalette) -> Self {
        Self {
            surface_color: color_to_linear_vec4(palette.surface_primary),
            accent_color: color_to_linear_vec4(palette.accent_orange),
            active_color: color_to_linear_vec4(palette.active_green),
            params: Vec4::new(8.0, 1.0, 0.0, 0.9),
        }
    }

    pub(crate) fn dock(palette: &UiPalette) -> Self {
        Self {
            surface_color: color_to_linear_vec4(palette.surface_primary),
            accent_color: color_to_linear_vec4(palette.accent_orange),
            active_color: color_to_linear_vec4(palette.active_green),
            params: Vec4::new(10.0, 1.0, 0.0, 1.0),
        }
    }

    pub(crate) fn card(palette: &UiPalette) -> Self {
        Self {
            surface_color: color_to_linear_vec4(palette.surface_elevated),
            accent_color: color_to_linear_vec4(palette.accent_orange),
            active_color: color_to_linear_vec4(palette.active_green),
            params: Vec4::new(11.0, 1.0, 0.85, 0.85),
        }
    }

    pub(crate) fn name_indicator(palette: &UiPalette, active: bool, opacity: f32) -> Self {
        let mut surface = color_to_linear_vec4(palette.surface_primary);
        surface.w = if active { 0.90 } else { 0.78 };
        let accent = if active {
            color_to_linear_vec4(palette.active_green)
        } else {
            color_to_linear_vec4(palette.accent_orange)
        };
        Self {
            surface_color: surface,
            accent_color: accent,
            active_color: color_to_linear_vec4(palette.active_green),
            params: Vec4::new(
                4.0,
                opacity.clamp(0.0, 1.0),
                if active { 0.9 } else { 0.0 },
                0.55,
            ),
        }
    }

    pub(crate) fn set_name_indicator_state(
        &mut self,
        palette: &UiPalette,
        active: bool,
        hovered: bool,
        opacity: f32,
    ) {
        self.surface_color = color_to_linear_vec4(if hovered {
            palette.surface_hover
        } else {
            palette.surface_primary
        });
        self.surface_color.w = if active || hovered { 0.92 } else { 0.76 };
        self.accent_color = if active {
            color_to_linear_vec4(palette.active_green)
        } else {
            color_to_linear_vec4(palette.accent_orange)
        };
        self.params.y = opacity.clamp(0.0, 1.0);
        self.params.z = if active {
            0.95
        } else if hovered {
            0.45
        } else {
            0.0
        };
    }
}

impl UiMaterial for PanelSurfaceMaterial {
    fn fragment_shader() -> ShaderRef {
        PANEL_SURFACE_SHADER.into()
    }
}
