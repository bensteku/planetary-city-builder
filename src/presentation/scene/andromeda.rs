mod profile;

use self::profile::andromeda_profile_mesh;
use super::{
    interstellar_view::InterstellarViewState, starfield_exposure::StarfieldBackgroundMaterialBase,
    starfield_view::StarfieldViewConfig, state::SystemCamera,
};
use crate::starfield::StarfieldOffsetM;
use bevy::{camera::visibility::NoFrustumCulling, light::NotShadowCaster, prelude::*};

const M31_VISIBLE_MAJOR_DIAMETER_PC: f64 = 40_000.0;
const M31_VISIBLE_MINOR_DIAMETER_PC: f64 = 13_500.0;
/// Meters per parsec; physical visible dimensions and fixture distance are both in parsecs.
const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;
/// Keep the galaxy in front of the all-sky diffuse mesh while remaining behind system objects.
const BACKGROUND_RADIUS_FAR_PLANE_FRACTION: f32 = 0.985;
/// M31's optical major axis is position angle 37.7 degrees at RA 00h42m44.3s, Dec +41d16m09s.
/// This unit vector is that tangent direction transformed into the fixed Galactic starfield frame.
const M31_MAJOR_AXIS_GALACTIC: StarfieldOffsetM =
    StarfieldOffsetM::new(-0.693_728_727_6, -0.089_457_227_3, 0.714_659_259_4);

#[derive(Component)]
pub(super) struct AndromedaDiffuseLayer;

pub(super) fn spawn_andromeda_layer(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    camera_entity: Entity,
) {
    let mesh = meshes.add(andromeda_profile_mesh());
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        unlit: true,
        ..default()
    });
    commands.spawn((
        Name::new("Andromeda Galaxy diffuse fixture"),
        AndromedaDiffuseLayer,
        StarfieldBackgroundMaterialBase::new(Color::WHITE),
        Mesh3d(mesh),
        MeshMaterial3d(material),
        super::interstellar_view::background_render_layers(),
        Transform::IDENTITY,
        Visibility::Hidden,
        NotShadowCaster,
        NoFrustumCulling,
        ChildOf(camera_entity),
    ));
}

pub(super) fn update_andromeda_layer_transform(
    camera: Single<(&Transform, &Projection), (With<SystemCamera>, Without<AndromedaDiffuseLayer>)>,
    starfield_view: Res<StarfieldViewConfig>,
    view_state: Res<InterstellarViewState>,
    mut layer: Single<
        (&mut Transform, &mut Visibility),
        (With<AndromedaDiffuseLayer>, Without<SystemCamera>),
    >,
) {
    let (camera_transform, projection) = *camera;
    let Projection::Perspective(perspective) = projection else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    if !perspective.far.is_finite() || perspective.far <= 0.0 {
        *layer.1 = Visibility::Hidden;
        return;
    }

    let active_view_input = view_state.transition_starfield_view_input(starfield_view.view_input());
    let Some((view_input, fixture)) = starfield_view.fixture_for_view_at(
        crate::starfield::StarfieldFixtureId::Andromeda,
        active_view_input,
    ) else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    let Some(offset) = fixture
        .position_m
        .offset_from(view_input.observer_position_m)
        .length_m()
    else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    if offset <= 0.0 {
        *layer.1 = Visibility::Hidden;
        return;
    }
    let Some(direction_system) = view_input.direction_to(fixture.position_m) else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    let direction_camera =
        camera_transform.rotation.inverse() * direction_to_vec3(direction_system);
    if !direction_camera.is_finite() || direction_camera.z >= 0.0 {
        *layer.1 = Visibility::Hidden;
        return;
    }

    let distance_pc = offset / METERS_PER_PARSEC;
    let major_angle_rad = 2.0 * (M31_VISIBLE_MAJOR_DIAMETER_PC / (2.0 * distance_pc)).atan();
    let minor_angle_rad = 2.0 * (M31_VISIBLE_MINOR_DIAMETER_PC / (2.0 * distance_pc)).atan();
    let proxy_radius = perspective.far * BACKGROUND_RADIUS_FAR_PLANE_FRACTION;
    let view_depth = -direction_camera.z * proxy_radius;
    let major_half_size = view_depth * (major_angle_rad as f32 * 0.5).tan();
    let minor_half_size = view_depth * (minor_angle_rad as f32 * 0.5).tan();
    if !major_half_size.is_finite()
        || !minor_half_size.is_finite()
        || major_half_size <= 0.0
        || minor_half_size <= 0.0
    {
        *layer.1 = Visibility::Hidden;
        return;
    }

    let Some(major_axis_system) = view_input
        .system_to_starfield_rotation
        .starfield_to_system(M31_MAJOR_AXIS_GALACTIC)
    else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    let major_axis_camera =
        camera_transform.rotation.inverse() * direction_to_vec3(major_axis_system);
    let Some(major_axis_screen) = Vec2::new(
        direction_camera.x * major_axis_camera.z - direction_camera.z * major_axis_camera.x,
        direction_camera.y * major_axis_camera.z - direction_camera.z * major_axis_camera.y,
    )
    .try_normalize() else {
        *layer.1 = Visibility::Hidden;
        return;
    };
    let angle = major_axis_screen.y.atan2(major_axis_screen.x);

    layer.0.translation = direction_camera * proxy_radius;
    layer.0.rotation = Quat::from_rotation_z(angle);
    layer.0.scale = Vec3::new(major_half_size, minor_half_size, 1.0);
    *layer.1 = Visibility::Visible;
}

fn direction_to_vec3(direction: StarfieldOffsetM) -> Vec3 {
    Vec3::new(
        direction.x_m as f32,
        direction.y_m as f32,
        direction.z_m as f32,
    )
}
