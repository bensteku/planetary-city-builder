mod actions;
mod display_scale;
mod navigation;
#[cfg(feature = "dev-control")]
mod remote;
mod scene;
mod ui;

pub use display_scale::{DisplayScale, ScaleMode};
pub use scene::{
    StarfieldPresentationSettings, StarfieldViewConfig, StarfieldViewConfigError, SystemScenePlugin,
};

#[cfg(feature = "dev-control")]
pub use remote::install_http_control;
