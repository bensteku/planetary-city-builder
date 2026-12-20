use super::state::PresentationState;
use crate::presentation::navigation::NavigationState;
use crate::universe::{BodyId, BodyKind};
use bevy::prelude::{Transform, Vec3};

pub(super) fn camera_transform(
    navigation: &NavigationState,
    presentation: &PresentationState,
) -> Transform {
    let (Some(body_id), Some(camera_position)) = (
        navigation.camera_aim_body_id(),
        navigation.camera_aim_position(),
    ) else {
        return navigation.pose.transform();
    };
    let Some(target_position) = body_position(body_id, presentation) else {
        return navigation.pose.transform();
    };
    let direction = target_position - camera_position;
    if direction.length_squared() <= f32::EPSILON {
        return navigation.pose.transform();
    }
    let up = if direction.normalize().cross(Vec3::Z).length_squared() > 1.0e-6 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    Transform::from_translation(camera_position).looking_at(target_position, up)
}

pub(super) fn look_at_body(
    body_id: BodyId,
    navigation: &mut NavigationState,
    presentation: &PresentationState,
    anchor_position: Option<Vec3>,
) -> Result<(), String> {
    let target_position = body_position(body_id, presentation)
        .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
    navigation.prepare_camera_aim(anchor_position);
    let camera_position = navigation
        .camera_aim_position()
        .unwrap_or_else(|| navigation.pose.transform().translation);
    if (target_position - camera_position).length_squared() <= f32::EPSILON {
        return Err(format!("body {body_id} is at the camera position"));
    }
    navigation.set_camera_aim(body_id, camera_position);
    Ok(())
}

pub(super) fn next_major_body_look_target(
    navigation: &NavigationState,
    presentation: &PresentationState,
) -> Option<BodyId> {
    let mut candidates: Vec<_> = presentation
        .bodies
        .iter()
        .enumerate()
        .filter(|(_, body)| body.kind != BodyKind::MinorMoon)
        .map(|(index, body)| {
            (
                presentation
                    .orbit_bounds
                    .get(index)
                    .copied()
                    .unwrap_or(f32::INFINITY),
                body.body_id,
            )
        })
        .collect();
    candidates.sort_by(|(first_extent, first_id), (second_extent, second_id)| {
        first_extent
            .total_cmp(second_extent)
            .then_with(|| first_id.cmp(second_id))
    });
    if candidates.is_empty() {
        return None;
    }
    let next_index = navigation
        .camera_aim_body_id()
        .and_then(|current| {
            candidates
                .iter()
                .position(|(_, body_id)| *body_id == current)
        })
        .map_or(0, |index| (index + 1) % candidates.len());
    candidates.get(next_index).map(|(_, body_id)| *body_id)
}

fn body_position(body_id: BodyId, presentation: &PresentationState) -> Option<Vec3> {
    let index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    presentation.display_positions.get(index).copied()
}
