use std::path::{Component, Path, PathBuf};

use bevy::{
    ecs::system::In,
    prelude::World,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::actions::ACTION_SCHEMA_VERSION;
use super::rejected;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptureRequest {
    schema_version: u32,
    file_name: String,
}

pub(super) fn capture_scene(
    In(params): In<Option<Value>>,
    world: &mut World,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: CaptureRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid capture request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if !valid_capture_file_name(&request.file_name) {
        return Ok(rejected(
            "file_name must be a plain .png filename using only ASCII letters, digits, '.', '-' or '_'",
        ));
    }

    let directory = Path::new("captures");
    if let Err(error) = std::fs::create_dir_all(directory) {
        return Ok(rejected(&format!("could not create captures/: {error}")));
    }
    let path = PathBuf::from(directory).join(&request.file_name);
    world
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path.clone()));

    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "status": "scheduled",
        "path": path.to_string_lossy()
    }))
}

fn valid_capture_file_name(file_name: &str) -> bool {
    if file_name.len() > 100
        || !file_name.ends_with(".png")
        || !file_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return false;
    }
    let mut components = Path::new(file_name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}
