mod profile;

use self::profile::{GALAXY_PROFILES, GalaxyProfile, profile_mesh};
use super::{
    interstellar_view::InterstellarViewState, starfield_exposure::StarfieldBackgroundMaterialBase,
    starfield_view::StarfieldViewConfig, state::SystemCamera,
};
use crate::starfield::{StarfieldOffsetM, StarfieldPositionM};
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};

/// Meters per parsec; profile extents and fixture distances are represented in parsecs.
const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;
/// Unlit galaxy billboards sit in front of the diffuse sky layer and behind system content.
const BACKGROUND_RADIUS_FAR_PLANE_FRACTION: f32 = 0.985;

#[derive(Component)]
pub(super) struct OtherGalaxyLayer(GalaxyProfile);

pub(super) fn spawn_other_galaxy_layers(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    camera_entity: Entity,
) {
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        unlit: true,
        ..default()
    });
    for profile in GALAXY_PROFILES {
        commands.spawn((
            Name::new(profile.id.display_name()),
            OtherGalaxyLayer(profile),
            StarfieldBackgroundMaterialBase::new(Color::WHITE),
            Mesh3d(meshes.add(profile_mesh(profile.appearance))),
            MeshMaterial3d(material.clone()),
            super::interstellar_view::background_render_layers(),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
            NoFrustumCulling,
            ChildOf(camera_entity),
        ));
    }
}

pub(super) fn update_other_galaxy_layer_transforms(
    camera: Single<(&Transform, &Projection), (With<SystemCamera>, Without<OtherGalaxyLayer>)>,
    starfield_view: Res<StarfieldViewConfig>,
    view_state: Res<InterstellarViewState>,
    mut layers: Query<(&OtherGalaxyLayer, &mut Transform, &mut Visibility), Without<SystemCamera>>,
) {
    let (camera_transform, projection) = *camera;
    let active_view_input = view_state.transition_starfield_view_input(starfield_view.view_input());
    let Projection::Perspective(perspective) = projection else {
        for (_, _, mut visibility) in &mut layers {
            *visibility = Visibility::Hidden;
        }
        return;
    };
    if !perspective.far.is_finite() || perspective.far <= 0.0 {
        for (_, _, mut visibility) in &mut layers {
            *visibility = Visibility::Hidden;
        }
        return;
    }

    for (layer, mut transform, mut visibility) in &mut layers {
        let Some((view_input, fixture)) =
            starfield_view.fixture_for_view_at(layer.0.id, active_view_input)
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let Some(updated_transform) = galaxy_layer_transform(
            layer.0,
            fixture.position_m,
            view_input,
            camera_transform,
            perspective.far,
        ) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *transform = updated_transform;
        *visibility = Visibility::Visible;
    }
}

fn galaxy_layer_transform(
    profile: GalaxyProfile,
    fixture_position: StarfieldPositionM,
    view_input: crate::starfield::StarfieldViewInput,
    camera_transform: &Transform,
    far_plane: f32,
) -> Option<Transform> {
    let distance_m = fixture_position
        .offset_from(view_input.observer_position_m)
        .length_m()?;
    if distance_m <= 0.0 {
        return None;
    }
    let direction_system = view_input.direction_to(fixture_position)?;
    let direction_camera =
        camera_transform.rotation.inverse() * direction_to_vec3(direction_system);
    if !direction_camera.is_finite() || direction_camera.z >= 0.0 {
        return None;
    }

    let distance_pc = distance_m / METERS_PER_PARSEC;
    let major_angle_rad = 2.0 * (profile.major_diameter_pc / (2.0 * distance_pc)).atan();
    let minor_angle_rad = 2.0 * (profile.minor_diameter_pc / (2.0 * distance_pc)).atan();
    let proxy_radius = far_plane * BACKGROUND_RADIUS_FAR_PLANE_FRACTION;
    let view_depth = -direction_camera.z * proxy_radius;
    let major_half_size = view_depth * (major_angle_rad as f32 * 0.5).tan();
    let minor_half_size = view_depth * (minor_angle_rad as f32 * 0.5).tan();
    if !major_half_size.is_finite()
        || !minor_half_size.is_finite()
        || major_half_size <= 0.0
        || minor_half_size <= 0.0
    {
        return None;
    }

    let major_axis_system = view_input
        .system_to_starfield_rotation
        .starfield_to_system(profile.major_axis_starfield)?;
    let major_axis_camera =
        camera_transform.rotation.inverse() * direction_to_vec3(major_axis_system);
    let major_axis_screen = Vec2::new(
        direction_camera.x * major_axis_camera.z - direction_camera.z * major_axis_camera.x,
        direction_camera.y * major_axis_camera.z - direction_camera.z * major_axis_camera.y,
    )
    .try_normalize()?;
    Some(Transform {
        translation: direction_camera * proxy_radius,
        rotation: Quat::from_rotation_z(major_axis_screen.y.atan2(major_axis_screen.x)),
        scale: Vec3::new(major_half_size, minor_half_size, 1.0),
    })
}

fn direction_to_vec3(direction: StarfieldOffsetM) -> Vec3 {
    Vec3::new(
        direction.x_m as f32,
        direction.y_m as f32,
        direction.z_m as f32,
    )
}
