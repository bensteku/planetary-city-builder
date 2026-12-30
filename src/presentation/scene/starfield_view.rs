mod candidates;
mod config;
mod system_cues;
mod system_sources;

pub(super) use candidates::update_distant_starfield_candidates;
pub use config::{StarfieldPresentationSettings, StarfieldViewConfig, StarfieldViewConfigError};
pub(in crate::presentation::scene) use system_cues::{
    point_on_camera_plane, project_global_position_to_system_screen,
    project_world_position_to_screen,
};
