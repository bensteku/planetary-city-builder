use bevy::{
    asset::Asset, prelude::Vec4, reflect::TypePath, render::render_resource::AsBindGroup,
    shader::ShaderRef, ui_render::prelude::UiMaterial,
};

const BOTTOM_BAR_SHADER: &str = "shaders/i1_bottom_bar.wesl";

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PanelSurfaceMaterial {
    #[uniform(0)]
    surface_color: Vec4,
    #[uniform(1)]
    accent_color: Vec4,
    #[uniform(2)]
    active_color: Vec4,
}

impl Default for PanelSurfaceMaterial {
    fn default() -> Self {
        Self {
            surface_color: Vec4::new(0.085, 0.018, 0.004, 0.82),
            accent_color: Vec4::new(1.0, 0.24, 0.025, 1.0),
            active_color: Vec4::new(0.34, 0.78, 0.065, 1.0),
        }
    }
}

impl UiMaterial for PanelSurfaceMaterial {
    fn fragment_shader() -> ShaderRef {
        BOTTOM_BAR_SHADER.into()
    }
}
