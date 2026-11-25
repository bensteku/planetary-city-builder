use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::{
    input::mouse::{MouseMotion, MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel},
    window::PrimaryWindow,
};

use crate::universe::OrbitElements;
use crate::universe::{BodyId, BodyKind, BodyRecord, OrbitalPosition, SandboxClock};

use super::DisplayScale;
use super::navigation::{
    CameraPose, FocusTarget, NavigationMode, NavigationState, PickCandidate, PickRay, pick_body,
};

const ORBIT_LINE_SEGMENTS: usize = 64;

pub struct SystemScenePlugin;

impl Plugin for SystemScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SandboxClock>()
            .init_resource::<DisplayScale>()
            .init_resource::<NavigationState>()
            .init_resource::<PresentationState>()
            .add_systems(Startup, spawn_system_scene)
            .add_systems(
                Update,
                (
                    advance_sandbox_clock,
                    animate_system_scene,
                    process_navigation_input,
                    update_navigation_camera,
                )
                    .chain(),
            );
    }
}

#[derive(Component)]
struct SystemCamera;

#[derive(Component)]
struct SelectionIndicator;

#[derive(Component)]
struct RenderProxy {
    body_id: BodyId,
}

type PrimaryWindowSingle<'w, 's> = Single<'w, 's, &'static Window, With<PrimaryWindow>>;
type SceneCameraSingle<'w, 's> = Single<
    'w,
    's,
    (
        &'static Camera,
        &'static GlobalTransform,
        &'static Projection,
    ),
    With<SystemCamera>,
>;
type MutableSceneCamera<'w, 's> = Single<
    'w,
    's,
    (
        &'static Camera,
        &'static mut Transform,
        &'static mut Projection,
    ),
    (With<SystemCamera>, Without<SelectionIndicator>),
>;
type MutableSelectionIndicator<'w, 's> = Single<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<SelectionIndicator>, Without<SystemCamera>),
>;

#[derive(Clone, Copy)]
pub(super) struct PresentationBody {
    pub(super) body_id: BodyId,
    pub(super) kind: BodyKind,
    pub(super) display_radius: f32,
    pub(super) domain_entity: Entity,
    pub(super) proxy_entity: Entity,
    pub(super) orbit_path_entity: Option<Entity>,
    pub(super) parent_index: Option<usize>,
}

#[derive(Resource, Default)]
pub(super) struct PresentationState {
    pub(super) bodies: Vec<PresentationBody>,
    pub(super) display_positions: Vec<Vec3>,
}

fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
) {
    let sphere_mesh = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("valid icosphere"));
    let material_handles = BodyMaterials {
        star: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.65, 0.24),
            emissive: LinearRgba::rgb(4.0, 1.7, 0.45),
            ..default()
        }),
        rocky_planet: materials.add(Color::srgb(0.21, 0.48, 0.76)),
        gas_giant: materials.add(Color::srgb(0.78, 0.47, 0.25)),
        rocky_moon: materials.add(Color::srgb(0.57, 0.59, 0.63)),
        icy_moon: materials.add(Color::srgb(0.62, 0.82, 0.91)),
    };

    let mut records: Vec<_> = body_records
        .iter()
        .map(|(entity, record)| {
            (
                entity,
                record.id,
                record.parent,
                record.kind,
                record.radius_m,
                record.orbit,
            )
        })
        .collect();
    records.sort_by_key(|record| record.1);
    presentation.bodies.reserve(records.len());
    presentation.display_positions.reserve(records.len());

    for (domain_entity, body_id, parent_id, kind, radius_m, orbit) in records {
        let parent_index = parent_id.and_then(|parent| {
            presentation
                .bodies
                .iter()
                .position(|body| body.body_id == parent)
        });
        let display_radius = display_scale.map_body_radius(radius_m, kind);
        let parent_display_radius = parent_index
            .map(|index| presentation.bodies[index].display_radius)
            .unwrap_or(0.0);
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {body_id}")),
                RenderProxy { body_id },
                Mesh3d(sphere_mesh.clone()),
                MeshMaterial3d(material_handles.for_kind(kind).clone()),
                Transform::from_scale(Vec3::splat(display_radius)),
            ))
            .id();
        let orbit_path_entity = orbit.map(|orbit| {
            let points = orbit_path_points(
                orbit,
                *display_scale,
                kind,
                parent_display_radius,
                display_radius,
            );
            let mut path_asset = GizmoAsset::new();
            path_asset.linestrip(points, orbit_color(kind));
            let handle = gizmo_assets.add(path_asset);
            commands
                .spawn((
                    Gizmo {
                        handle,
                        line_config: GizmoLineConfig {
                            width: 1.5,
                            ..default()
                        },
                        depth_bias: -0.01,
                    },
                    Transform::default(),
                ))
                .id()
        });
        presentation.bodies.push(PresentationBody {
            body_id,
            kind,
            display_radius,
            domain_entity,
            proxy_entity,
            orbit_path_entity,
            parent_index,
        });
    }

    let mut selection_ring = GizmoAsset::new();
    let ring_points: Vec<_> = (0..=64)
        .map(|step| {
            let angle = std::f32::consts::TAU * step as f32 / 64.0;
            Vec3::new(angle.cos(), angle.sin(), 0.0)
        })
        .collect();
    selection_ring.linestrip(ring_points, Color::srgb(1.0, 0.92, 0.25));
    let selection_ring_handle = gizmo_assets.add(selection_ring);
    commands.spawn((
        SelectionIndicator,
        Gizmo {
            handle: selection_ring_handle,
            line_config: GizmoLineConfig {
                width: 2.0,
                ..default()
            },
            depth_bias: -0.02,
        },
        Transform::default(),
        Visibility::Hidden,
    ));

    commands.spawn((
        Camera3d::default(),
        CameraPose::overview_default().transform(),
        SystemCamera,
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.83, 0.62),
            intensity: 5_000_000.0,
            range: 128.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(Vec3::ZERO),
    ));
}

fn advance_sandbox_clock(time: Res<Time<Real>>, mut clock: ResMut<SandboxClock>) {
    if let Err(error) = clock.advance(time.delta_secs_f64()) {
        error!("sandbox clock failed to advance: {error}");
    }
}

#[derive(SystemParam)]
struct NavigationInput<'w, 's> {
    time: Res<'w, Time<Real>>,
    mouse_buttons: Res<'w, ButtonInput<MouseButton>>,
    keyboard: Res<'w, ButtonInput<KeyCode>>,
    scroll_pixels_per_line: Res<'w, MouseScrollPixelsPerLine>,
    mouse_motion: MessageReader<'w, 's, MouseMotion>,
    mouse_wheel: MessageReader<'w, 's, MouseWheel>,
    window: PrimaryWindowSingle<'w, 's>,
    camera: SceneCameraSingle<'w, 's>,
    navigation: ResMut<'w, NavigationState>,
    display_scale: Res<'w, DisplayScale>,
    presentation: Res<'w, PresentationState>,
    body_records: Query<'w, 's, &'static BodyRecord>,
}

fn process_navigation_input(input: NavigationInput) {
    let NavigationInput {
        time,
        mouse_buttons,
        keyboard,
        scroll_pixels_per_line,
        mut mouse_motion,
        mut mouse_wheel,
        window,
        camera,
        mut navigation,
        display_scale,
        presentation,
        body_records,
    } = input;
    let (camera, camera_transform, projection) = *camera;
    let logical_viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    let physical_viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let viewport_physical = physical_viewport.as_vec2();
    let vertical_fov = vertical_fov(projection);
    let anchor_position = navigation_anchor_position(&navigation, &presentation, &body_records);

    if keyboard.just_pressed(KeyCode::Escape) {
        if navigation.mode == NavigationMode::Overview {
            navigation.clear_selection();
        } else {
            navigation.return_to_overview();
        }
    }

    if mouse_buttons.just_pressed(MouseButton::Left) {
        navigation.left_dragged = false;
        navigation.left_drag_accumulated = Vec2::ZERO;
        navigation.left_drag_distance = 0.0;
    }

    let (mouse_delta_physical, mouse_path_length) = mouse_motion
        .read()
        .fold((Vec2::ZERO, 0.0), |(sum, distance), event| {
            (sum + event.delta, distance + event.delta.length())
        });
    if mouse_buttons.pressed(MouseButton::Left) && mouse_delta_physical != Vec2::ZERO {
        navigation.left_drag_accumulated += mouse_delta_physical;
        navigation.left_drag_distance += mouse_path_length;
        if !navigation.left_dragged && navigation.left_drag_distance >= 5.0 {
            navigation.left_dragged = true;
            let accumulated = navigation.left_drag_accumulated;
            navigation.orbit(accumulated, viewport_physical, anchor_position);
            navigation.left_drag_accumulated = Vec2::ZERO;
        } else if navigation.left_dragged {
            navigation.orbit(mouse_delta_physical, viewport_physical, anchor_position);
            navigation.left_drag_accumulated = Vec2::ZERO;
        }
    }

    if mouse_buttons.pressed(MouseButton::Right) && mouse_delta_physical != Vec2::ZERO {
        navigation.pan(
            mouse_delta_physical,
            physical_viewport.y as f32,
            anchor_position,
        );
    }

    let scroll_steps = mouse_wheel.read().fold(0.0, |sum, event| {
        sum + match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / *scroll_pixels_per_line,
        }
    });
    if scroll_steps != 0.0 {
        navigation.zoom(scroll_steps, anchor_position);
    }

    if mouse_buttons.just_released(MouseButton::Left) {
        if !navigation.left_dragged
            && let Some(cursor_position) = window.cursor_position()
            && let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_position)
        {
            let candidates = presentation
                .bodies
                .iter()
                .zip(presentation.display_positions.iter())
                .map(|(body, center)| PickCandidate {
                    body_id: body.body_id,
                    center: *center,
                    radius: body.display_radius,
                });
            let selected = pick_body(
                PickRay {
                    origin: ray.origin,
                    direction: ray.direction.as_vec3(),
                },
                candidates,
                logical_viewport.y,
                vertical_fov,
                8.0,
            );
            if let Some(body_id) = selected
                && let Some(focus_target) = focus_target_for_body(
                    body_id,
                    navigation.pose,
                    *display_scale,
                    &presentation,
                    &body_records,
                )
            {
                info!("selected {body_id}");
                navigation.start_focus(focus_target);
            } else {
                navigation.clear_selection();
            }
        }
        navigation.left_dragged = false;
        navigation.left_drag_accumulated = Vec2::ZERO;
        navigation.left_drag_distance = 0.0;
    }

    let current_anchor_position =
        navigation_anchor_position(&navigation, &presentation, &body_records);
    navigation.advance(time.delta_secs(), current_anchor_position);
}

fn update_navigation_camera(
    mut navigation: ResMut<NavigationState>,
    presentation: Res<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut camera: MutableSceneCamera,
    mut selection_indicator: MutableSelectionIndicator,
) {
    let (camera, transform, projection) = &mut *camera;
    let camera = *camera;
    let camera_transform = navigation.pose.transform();
    **transform = camera_transform;
    if let Projection::Perspective(perspective) = &mut **projection {
        perspective.near = (navigation.pose.distance * 0.001).clamp(0.01, 0.1);
        perspective.far = (navigation.pose.distance + 300.0).clamp(512.0, 1024.0);
    }

    let (indicator_transform, indicator_visibility) = &mut *selection_indicator;
    let Some(selected_body_id) = navigation.selected_body else {
        **indicator_visibility = Visibility::Hidden;
        return;
    };
    let Some(selected_index) = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == selected_body_id)
    else {
        if navigation.mode == NavigationMode::Overview {
            navigation.clear_selection();
        }
        **indicator_visibility = Visibility::Hidden;
        return;
    };
    let selected_body = presentation.bodies[selected_index];
    if body_records.get(selected_body.domain_entity).is_err() {
        if navigation.mode == NavigationMode::Overview {
            navigation.clear_selection();
        }
        **indicator_visibility = Visibility::Hidden;
        return;
    }
    let Some(&selected_position) = presentation.display_positions.get(selected_index) else {
        **indicator_visibility = Visibility::Hidden;
        return;
    };

    **indicator_visibility = Visibility::Visible;
    indicator_transform.translation = selected_position;
    indicator_transform.rotation = camera_transform.rotation;
    let camera_position = camera_transform.translation;
    let depth = camera_position.distance(selected_position).max(0.05);
    let logical_viewport_height = camera.logical_viewport_size().map_or(720.0, |size| size.y);
    let minimum_radius =
        8.0 * 2.0 * depth * (std::f32::consts::FRAC_PI_4 * 0.5).tan() / logical_viewport_height;
    let radius = (selected_body.display_radius * 1.6).max(minimum_radius);
    indicator_transform.scale = Vec3::splat(radius);
}

fn navigation_anchor_position(
    navigation: &NavigationState,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<Vec3> {
    let body_id = navigation
        .transition_body()
        .or_else(|| navigation.focused_body())?;
    display_position_for_body(body_id, presentation, body_records)?;
    let anchor_id = navigation
        .transition_anchor()
        .or_else(|| navigation.focused_anchor())?;
    display_position_for_body(anchor_id, presentation, body_records)
}

fn display_position_for_body(
    body_id: BodyId,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<Vec3> {
    let index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    let body = presentation.bodies.get(index)?;
    body_records.get(body.domain_entity).ok()?;
    presentation.display_positions.get(index).copied()
}

fn focus_target_for_body(
    body_id: BodyId,
    current_pose: CameraPose,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<FocusTarget> {
    let body_index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    let body_link = presentation.bodies.get(body_index)?;
    let body = body_records.get(body_link.domain_entity).ok()?;

    let (anchor_body_id, frame_radius, minimum_distance) = match body.kind {
        BodyKind::RockyMoon | BodyKind::IcyMoon => {
            let anchor_body_id = body.parent?;
            let parent_index = presentation
                .bodies
                .iter()
                .position(|parent| parent.body_id == anchor_body_id)?;
            let parent_link = presentation.bodies.get(parent_index)?;
            body_records.get(parent_link.domain_entity).ok()?;
            let orbit = body.orbit?;
            let apoapsis = orbit.position_at_mean_anomaly(std::f64::consts::PI).ok()?;
            let moon_orbit_extent = display_scale
                .map_orbital_offset(
                    apoapsis,
                    body.kind,
                    parent_link.display_radius,
                    body_link.display_radius,
                )
                .length();
            (
                anchor_body_id,
                moon_orbit_extent + body_link.display_radius,
                parent_link.display_radius * 1.25,
            )
        }
        BodyKind::Star | BodyKind::RockyPlanet | BodyKind::GasGiant => (
            body_id,
            body_link.display_radius,
            body_link.display_radius * 1.25,
        ),
    };

    let framing_fraction = match body.kind {
        BodyKind::RockyMoon | BodyKind::IcyMoon => 0.55,
        BodyKind::Star | BodyKind::RockyPlanet | BodyKind::GasGiant => 0.30,
    };
    let distance = (frame_radius / (framing_fraction * (std::f32::consts::FRAC_PI_4 * 0.5).tan()))
        .clamp(minimum_distance.max(0.1), 500.0);

    Some(FocusTarget {
        body_id,
        anchor_body_id,
        target_offset: Vec3::ZERO,
        yaw_rad: current_pose.yaw_rad,
        pitch_rad: current_pose.pitch_rad,
        distance,
        minimum_distance,
    })
}

fn vertical_fov(projection: &Projection) -> f32 {
    match projection {
        Projection::Perspective(perspective) => perspective.fov,
        _ => std::f32::consts::FRAC_PI_4,
    }
}

fn animate_system_scene(
    clock: Res<SandboxClock>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
    body_records: Query<&BodyRecord>,
    mut render_proxies: Query<(&RenderProxy, &mut Transform), Without<Gizmo>>,
    mut orbit_paths: Query<&mut Transform, With<Gizmo>>,
) {
    presentation.display_positions.clear();

    for index in 0..presentation.bodies.len() {
        let body_link = presentation.bodies[index];
        let parent_display_position = body_link
            .parent_index
            .and_then(|parent_index| presentation.display_positions.get(parent_index).copied())
            .unwrap_or(Vec3::ZERO);
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            presentation.display_positions.push(parent_display_position);
            continue;
        };

        let display_position =
            if let (Some(parent_index), Some(orbit)) = (body_link.parent_index, body.orbit) {
                let parent = presentation.bodies[parent_index];
                let Ok(parent_body) = body_records.get(parent.domain_entity) else {
                    presentation.display_positions.push(parent_display_position);
                    continue;
                };
                match orbit.position_at_seconds(
                    parent_body.mass_kg,
                    body.mass_kg,
                    clock.elapsed_seconds(),
                ) {
                    Ok(local_position_m) => {
                        parent_display_position
                            + display_scale.map_orbital_offset(
                                local_position_m,
                                body_link.kind,
                                parent.display_radius,
                                body_link.display_radius,
                            )
                    }
                    Err(error) => {
                        error!(
                            "could not evaluate orbit for {}: {error}",
                            body_link.body_id
                        );
                        parent_display_position
                    }
                }
            } else {
                Vec3::ZERO
            };
        presentation.display_positions.push(display_position);

        if let Ok((proxy, mut transform)) = render_proxies.get_mut(body_link.proxy_entity) {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            transform.translation = display_position;
        }

        if let Some(orbit_path_entity) = body_link.orbit_path_entity
            && let Ok(mut transform) = orbit_paths.get_mut(orbit_path_entity)
        {
            transform.translation = parent_display_position;
        }
    }
}

struct BodyMaterials {
    star: Handle<StandardMaterial>,
    rocky_planet: Handle<StandardMaterial>,
    gas_giant: Handle<StandardMaterial>,
    rocky_moon: Handle<StandardMaterial>,
    icy_moon: Handle<StandardMaterial>,
}

impl BodyMaterials {
    fn for_kind(&self, kind: BodyKind) -> &Handle<StandardMaterial> {
        match kind {
            BodyKind::Star => &self.star,
            BodyKind::RockyPlanet => &self.rocky_planet,
            BodyKind::GasGiant => &self.gas_giant,
            BodyKind::RockyMoon => &self.rocky_moon,
            BodyKind::IcyMoon => &self.icy_moon,
        }
    }
}

fn orbit_path_points(
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
) -> Vec<Vec3> {
    (0..=ORBIT_LINE_SEGMENTS)
        .map(|step| {
            let mean_anomaly = orbit.mean_anomaly_at_epoch_rad
                + std::f64::consts::TAU * step as f64 / ORBIT_LINE_SEGMENTS as f64;
            orbit
                .position_at_mean_anomaly(mean_anomaly)
                .unwrap_or(OrbitalPosition::ZERO)
        })
        .map(|position| {
            display_scale.map_orbital_offset(
                position,
                body_kind,
                parent_display_radius,
                body_display_radius,
            )
        })
        .collect()
}

fn orbit_color(kind: BodyKind) -> Color {
    match kind {
        BodyKind::RockyPlanet => Color::srgba(0.35, 0.63, 0.95, 0.7),
        BodyKind::GasGiant => Color::srgba(0.95, 0.65, 0.38, 0.72),
        BodyKind::RockyMoon | BodyKind::IcyMoon => Color::srgba(0.72, 0.78, 0.88, 0.58),
        BodyKind::Star => Color::WHITE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_systems_run_in_a_headless_world() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(bevy::input::InputPlugin)
            .init_resource::<NavigationState>()
            .init_resource::<DisplayScale>()
            .init_resource::<PresentationState>()
            .add_systems(
                Update,
                (process_navigation_input, update_navigation_camera).chain(),
            );
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.world_mut().spawn((
            Camera::default(),
            Projection::Perspective(PerspectiveProjection::default()),
            GlobalTransform::IDENTITY,
            Transform::default(),
            SystemCamera,
        ));
        app.world_mut()
            .spawn((SelectionIndicator, Transform::default(), Visibility::Hidden));

        app.update();
    }
}
