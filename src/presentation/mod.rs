mod actions;
mod display_scale;
mod name_catalog;
mod navigation;
#[cfg(feature = "dev-control")]
mod remote;
mod scene;
mod ui;

pub use display_scale::{DisplayScale, ScaleMode};
pub use name_catalog::NameListCatalogResource;
pub use scene::{
    StarfieldPresentationSettings, StarfieldViewConfig, StarfieldViewConfigError, SystemScenePlugin,
};

#[cfg(feature = "dev-control")]
pub use remote::install_http_control;
