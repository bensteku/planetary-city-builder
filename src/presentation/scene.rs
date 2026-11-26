use bevy::camera::Exposure;
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::{
    input::mouse::{MouseMotion, MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel},
    material::OpaqueRendererMethod,
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    window::PrimaryWindow,
};

use crate::universe::OrbitElements;
use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyRecord, OrbitalPosition, SOLAR_MASS_KG, SandboxClock,
};

use super::actions::{ActionQueue, GameAction, MAX_ACTIONS_PER_FRAME};
use super::navigation::{
    CameraPose, FocusTarget, NavigationMode, NavigationState, PickCandidate, PickRay, pick_body,
};
use super::{DisplayScale, ScaleMode};

const ORBIT_LINE_SEGMENTS: usize = 64;
const SOLAR_ILLUMINANCE_AT_ONE_AU_LUX: f64 = 127_000.0;
const SOLAR_LUMINOSITY_MASS_EXPONENT: f64 = 3.5;
const DEFAULT_AMBIENT_COLOR_SRGB: [f32; 3] = [0.25, 0.30, 0.42];
const DEFAULT_AMBIENT_BRIGHTNESS: f32 = 0.8;
const SOLAR_MAPPED_SHADER_PATH: &str = "shaders/solar_mapped_material.wesl";

type SolarMappedMaterial = ExtendedMaterial<StandardMaterial, SolarMappedLighting>;

pub struct SystemScenePlugin;

impl Plugin for SystemScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(
                DEFAULT_AMBIENT_COLOR_SRGB[0],
                DEFAULT_AMBIENT_COLOR_SRGB[1],
                DEFAULT_AMBIENT_COLOR_SRGB[2],
            ),
            brightness: DEFAULT_AMBIENT_BRIGHTNESS,
            ..default()
        })
        .init_resource::<SandboxClock>()
        .init_resource::<DisplayScale>()
        .init_resource::<NavigationState>()
        .init_resource::<ActionQueue>()
        .init_resource::<PresentationState>()
        .add_plugins(MaterialPlugin::<SolarMappedMaterial>::default())
        .add_systems(Startup, spawn_system_scene)
        .add_systems(
            Update,
            (
                advance_sandbox_clock,
                process_navigation_input,
                process_game_actions,
                animate_system_scene,
                advance_navigation_state,
                update_navigation_camera,
            )
                .chain(),
        );
    }
}

#[derive(Component)]
pub(super) struct SystemCamera;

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

#[derive(Clone)]
pub(super) struct PresentationBody {
    pub(super) body_id: BodyId,
    pub(super) kind: BodyKind,
    pub(super) presentation_radius: f32,
    pub(super) domain_entity: Entity,
    pub(super) proxy_entity: Entity,
    pub(super) parent_index: Option<usize>,
    material: Handle<SolarMappedMaterial>,
    physical_radius_m: f64,
}

#[derive(Resource, Default)]
pub(super) struct PresentationState {
    pub(super) bodies: Vec<PresentationBody>,
    pub(super) display_positions: Vec<Vec3>,
    pub(super) display_radii: Vec<f32>,
    physical_positions_m: Vec<DVec3>,
    orbit_bounds: Vec<f32>,
    system_pan_radius: f32,
}

fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
) {
    let sphere_mesh = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("valid icosphere"));

    let mut records: Vec<_> = body_records
        .iter()
        .map(|(entity, record)| {
            (
                entity,
                record.id,
                record.parent,
                record.kind,
                record.radius_m,
                record.mass_kg,
            )
        })
        .collect();
    records.sort_by_key(|record| record.1);
    let star_mass_kg = records
        .iter()
        .find(|record| record.3 == BodyKind::Star)
        .map(|record| record.5)
        .unwrap_or(SOLAR_MASS_KG);
    let star_luminous_power_lm = solar_luminous_power_lm(star_mass_kg);
    presentation.bodies.reserve(records.len());
    presentation.display_positions.reserve(records.len());
    presentation.display_radii.reserve(records.len());
    presentation.physical_positions_m.reserve(records.len());
    presentation.orbit_bounds.reserve(records.len());

    for (domain_entity, body_id, parent_id, kind, radius_m, _mass_kg) in records {
        let parent_index = parent_id.and_then(|parent| {
            presentation
                .bodies
                .iter()
                .position(|body| body.body_id == parent)
        });
        let presentation_radius = display_scale.map_body_radius(radius_m, kind);
        let material = materials.add(SolarMappedMaterial {
            base: body_material_for_kind(kind),
            extension: SolarMappedLighting {
                position_transform: Vec4::new(1.0, 0.0, 0.0, 0.0),
            },
        });
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {body_id}")),
                RenderProxy { body_id },
                Mesh3d(sphere_mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_scale(Vec3::splat(presentation_radius)),
            ))
            .id();
        presentation.bodies.push(PresentationBody {
            body_id,
            kind,
            presentation_radius,
            domain_entity,
            proxy_entity,
            parent_index,
            material,
            physical_radius_m: radius_m,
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
        Exposure::SUNLIGHT,
        CameraPose::overview_default().transform(),
        SystemCamera,
    ));
    commands.spawn((
        PointLight {
            color: Color::WHITE,
            intensity: star_luminous_power_lm,
            range: 1_024.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(Vec3::ZERO),
    ));
}

fn body_candidates(
    presentation: &PresentationState,
) -> impl Iterator<Item = PickCandidate> + Clone + '_ {
    presentation
        .bodies
        .iter()
        .zip(presentation.display_positions.iter())
        .zip(presentation.display_radii.iter())
        .map(|((body, center), radius)| PickCandidate {
            body_id: body.body_id,
            center: *center,
            radius: *radius,
        })
}

fn advance_sandbox_clock(time: Res<Time<Real>>, mut clock: ResMut<SandboxClock>) {
    if let Err(error) = clock.advance(time.delta_secs_f64()) {
        error!("sandbox clock failed to advance: {error}");
    }
}

#[derive(SystemParam)]
struct NavigationInput<'w, 's> {
    mouse_buttons: Res<'w, ButtonInput<MouseButton>>,
    keyboard: Res<'w, ButtonInput<KeyCode>>,
    scroll_pixels_per_line: Res<'w, MouseScrollPixelsPerLine>,
    mouse_motion: MessageReader<'w, 's, MouseMotion>,
    mouse_wheel: MessageReader<'w, 's, MouseWheel>,
    window: PrimaryWindowSingle<'w, 's>,
    camera: SceneCameraSingle<'w, 's>,
    navigation: ResMut<'w, NavigationState>,
    clock: Res<'w, SandboxClock>,
    actions: ResMut<'w, ActionQueue>,
    presentation: Res<'w, PresentationState>,
}

fn process_navigation_input(input: NavigationInput) {
    let NavigationInput {
        mouse_buttons,
        keyboard,
        scroll_pixels_per_line,
        mut mouse_motion,
        mut mouse_wheel,
        window,
        camera,
        mut navigation,
        clock,
        mut actions,
        presentation,
    } = input;
    let (camera, _, projection) = *camera;
    let logical_viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    if keyboard.just_pressed(KeyCode::Escape) {
        if navigation.mode == NavigationMode::Overview {
            actions.push_local(GameAction::ClearSelection);
        } else {
            actions.push_local(GameAction::ReturnToOverview);
        }
    }

    if keyboard.just_pressed(KeyCode::KeyS) {
        actions.push_local(GameAction::CycleScaleMode);
    }

    if keyboard.just_pressed(KeyCode::Space) {
        actions.push_local(if clock.is_paused() {
            GameAction::ResumeTime
        } else {
            GameAction::PauseTime
        });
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
            actions.push_local(GameAction::OrbitCamera {
                delta_physical_px: accumulated.to_array(),
            });
            navigation.left_drag_accumulated = Vec2::ZERO;
        } else if navigation.left_dragged {
            actions.push_local(GameAction::OrbitCamera {
                delta_physical_px: mouse_delta_physical.to_array(),
            });
            navigation.left_drag_accumulated = Vec2::ZERO;
        }
    }

    if mouse_buttons.pressed(MouseButton::Right) && mouse_delta_physical != Vec2::ZERO {
        actions.push_local(GameAction::PanCamera {
            delta_physical_px: mouse_delta_physical.to_array(),
        });
    }

    let interaction_camera_transform = GlobalTransform::from(navigation.pose.transform());
    let scroll_steps = mouse_wheel.read().fold(0.0, |sum, event| {
        sum + match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / *scroll_pixels_per_line,
        }
    });
    if scroll_steps != 0.0 {
        actions.push_local(GameAction::ZoomCamera {
            wheel_steps: scroll_steps,
        });
    }

    if mouse_buttons.just_released(MouseButton::Left) {
        if !navigation.left_dragged
            && let Some(cursor_position) = window.cursor_position()
            && let Ok(ray) =
                camera.viewport_to_world(&interaction_camera_transform, cursor_position)
        {
            let selected = pick_body(
                PickRay {
                    origin: ray.origin,
                    direction: ray.direction.as_vec3(),
                },
                body_candidates(&presentation),
                logical_viewport.y,
                vertical_fov(projection),
                8.0,
            );
            if let Some(body_id) = selected {
                info!("selected {body_id}");
                actions.push_local(GameAction::FocusBody { body_id });
            } else {
                actions.push_local(GameAction::ClearSelection);
            }
        }
        navigation.left_dragged = false;
        navigation.left_drag_accumulated = Vec2::ZERO;
        navigation.left_drag_distance = 0.0;
    }
}

#[derive(SystemParam)]
struct GameActionExecution<'w, 's> {
    time: Res<'w, Time<Real>>,
    window: PrimaryWindowSingle<'w, 's>,
    camera: SceneCameraSingle<'w, 's>,
    navigation: ResMut<'w, NavigationState>,
    display_scale: ResMut<'w, DisplayScale>,
    clock: ResMut<'w, SandboxClock>,
    ambient_light: ResMut<'w, GlobalAmbientLight>,
    actions: ResMut<'w, ActionQueue>,
    presentation: Res<'w, PresentationState>,
    body_records: Query<'w, 's, &'static BodyRecord>,
}

fn process_game_actions(context: GameActionExecution) {
    let GameActionExecution {
        time,
        window,
        camera,
        mut navigation,
        mut display_scale,
        mut clock,
        mut ambient_light,
        mut actions,
        presentation,
        body_records,
    } = context;
    let (camera, _, projection) = *camera;
    let logical_viewport = camera
        .logical_viewport_size()
        .unwrap_or_else(|| window.size());
    let physical_viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    for _ in 0..MAX_ACTIONS_PER_FRAME {
        let Some(command) = actions.pop_next_for_frame() else {
            break;
        };
        let result = apply_game_action(
            command.action,
            &mut navigation,
            &mut display_scale,
            &mut clock,
            &mut ambient_light,
            camera,
            projection,
            logical_viewport,
            physical_viewport.as_vec2(),
            &presentation,
            &body_records,
        );
        if let Err(message) = &result {
            warn!("game action rejected: {message}");
        }
        #[cfg(feature = "dev-control")]
        actions.complete(command.request_id, command.action, result);

        #[cfg(not(feature = "dev-control"))]
        let _ = result;
    }

    display_scale.advance(time.delta_secs(), navigation.pose.distance);
}

#[allow(clippy::too_many_arguments)]
fn apply_game_action(
    action: GameAction,
    navigation: &mut NavigationState,
    display_scale: &mut DisplayScale,
    clock: &mut SandboxClock,
    ambient_light: &mut GlobalAmbientLight,
    camera: &Camera,
    projection: &Projection,
    logical_viewport: Vec2,
    physical_viewport: Vec2,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Result<(), String> {
    action.validate()?;
    let anchor_position = navigation_anchor_position(navigation, presentation, body_records);
    match action {
        GameAction::OrbitCamera { delta_physical_px } => navigation.orbit(
            Vec2::from_array(delta_physical_px),
            physical_viewport,
            anchor_position,
        ),
        GameAction::PanCamera { delta_physical_px } => navigation.pan(
            Vec2::from_array(delta_physical_px),
            physical_viewport.y,
            anchor_position,
            presentation.system_pan_radius,
            body_candidates(presentation),
        ),
        GameAction::ZoomCamera { wheel_steps } => {
            let centered_body = camera
                .viewport_to_world(
                    &GlobalTransform::from(navigation.pose.transform()),
                    logical_viewport * 0.5,
                )
                .ok()
                .and_then(|ray| {
                    pick_body(
                        PickRay {
                            origin: ray.origin,
                            direction: ray.direction.as_vec3(),
                        },
                        body_candidates(presentation),
                        logical_viewport.y,
                        vertical_fov(projection),
                        0.0,
                    )
                });
            let overview_minimum_distance = centered_body
                .and_then(|body_id| {
                    let body_index = presentation
                        .bodies
                        .iter()
                        .position(|body| body.body_id == body_id)?;
                    let body_link = presentation.bodies.get(body_index)?;
                    let body = body_records.get(body_link.domain_entity).ok()?;
                    let body_center = *presentation.display_positions.get(body_index)?;
                    let radius = display_scale.map_body_radius_blended(
                        body.radius_m,
                        body.kind,
                        display_scale.focus_radius_blend(),
                    );
                    let max_view_fraction =
                        display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
                    let camera_position = navigation.pose.transform().translation;
                    let view_direction =
                        (navigation.pose.target - camera_position).try_normalize()?;
                    let body_depth_from_target =
                        (body_center - navigation.pose.target).dot(view_direction);
                    let framing_distance =
                        radius / (max_view_fraction * (vertical_fov(projection) * 0.5).tan());
                    Some((framing_distance - body_depth_from_target).max(1.0e-5))
                })
                .unwrap_or(10.0);
            navigation.zoom(
                wheel_steps,
                anchor_position,
                overview_minimum_distance,
                body_candidates(presentation),
            );
        }
        GameAction::FocusBody { body_id } => {
            let focus_target = focus_target_for_body(
                body_id,
                navigation.pose,
                *display_scale,
                presentation,
                body_records,
                FocusFrame {
                    elapsed_seconds: clock.elapsed_seconds(),
                    viewport_size: physical_viewport,
                    vertical_fov_rad: vertical_fov(projection),
                },
            )
            .ok_or_else(|| format!("body {body_id} does not exist in the current scene"))?;
            navigation.start_focus(focus_target);
        }
        GameAction::ReturnToOverview => navigation.return_to_overview(),
        GameAction::ClearSelection => navigation.clear_selection(),
        GameAction::CycleScaleMode => {
            info!("scale mode: {:?}", display_scale.cycle_mode());
            retarget_focused_body_for_scale_mode(
                navigation,
                *display_scale,
                presentation,
                body_records,
                FocusFrame {
                    elapsed_seconds: clock.elapsed_seconds(),
                    viewport_size: physical_viewport,
                    vertical_fov_rad: vertical_fov(projection),
                },
            );
        }
        GameAction::SetScaleMode { mode } => {
            display_scale.set_mode(mode);
            retarget_focused_body_for_scale_mode(
                navigation,
                *display_scale,
                presentation,
                body_records,
                FocusFrame {
                    elapsed_seconds: clock.elapsed_seconds(),
                    viewport_size: physical_viewport,
                    vertical_fov_rad: vertical_fov(projection),
                },
            );
        }
        GameAction::PauseTime => clock.set_paused(true),
        GameAction::ResumeTime => clock.set_paused(false),
        GameAction::SetSimulationTime { elapsed_seconds } => clock
            .set_elapsed_seconds(elapsed_seconds)
            .map_err(|error| error.to_string())?,
        GameAction::SetAmbientLight {
            color_srgb,
            brightness,
        } => {
            ambient_light.color = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]);
            ambient_light.brightness = brightness;
        }
    }
    Ok(())
}

fn advance_navigation_state(
    time: Res<Time<Real>>,
    mut navigation: ResMut<NavigationState>,
    presentation: Res<PresentationState>,
    body_records: Query<&BodyRecord>,
) {
    let anchor_position = navigation_anchor_position(&navigation, &presentation, &body_records);
    navigation.update_overview_target_for_system(presentation.system_pan_radius);
    navigation.advance(time.delta_secs(), anchor_position);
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
        perspective.near = (navigation.pose.distance * 0.001).clamp(1.0e-5, 0.1);
        let camera_position = camera_transform.translation;
        let farthest_body = presentation
            .display_positions
            .iter()
            .zip(presentation.display_radii.iter())
            .map(|(position, radius)| camera_position.distance(*position) + radius)
            .fold(512.0_f32, f32::max);
        perspective.far = (farthest_body + 32.0).clamp(512.0, 10_000.0);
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
    let selected_body = &presentation.bodies[selected_index];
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
    let Some(&selected_body_radius) = presentation.display_radii.get(selected_index) else {
        **indicator_visibility = Visibility::Hidden;
        return;
    };
    let radius = (selected_body_radius * 1.6).max(minimum_radius);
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

#[derive(Clone, Copy)]
struct FocusFrame {
    elapsed_seconds: f64,
    viewport_size: Vec2,
    vertical_fov_rad: f32,
}

fn retarget_focused_body_for_scale_mode(
    navigation: &mut NavigationState,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    frame: FocusFrame,
) {
    if !matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    ) {
        return;
    }
    let Some(body_id) = navigation.selected_body else {
        return;
    };
    if let Some(target) = focus_target_for_body(
        body_id,
        navigation.pose,
        display_scale,
        presentation,
        body_records,
        frame,
    ) {
        navigation.start_focus(target);
    }
}

fn focus_target_for_body(
    body_id: BodyId,
    current_pose: CameraPose,
    display_scale: DisplayScale,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    frame: FocusFrame,
) -> Option<FocusTarget> {
    let FocusFrame {
        elapsed_seconds,
        viewport_size,
        vertical_fov_rad,
    } = frame;
    let body_index = presentation
        .bodies
        .iter()
        .position(|body| body.body_id == body_id)?;
    let body_link = presentation.bodies.get(body_index)?;
    let body = body_records.get(body_link.domain_entity).ok()?;
    let focal_body_radius = display_scale.map_body_radius_blended(
        body.radius_m,
        body.kind,
        display_scale.focus_radius_blend(),
    );
    let max_view_fraction = display_scale.max_zoom_view_fraction(body.kind, body.radius_m);
    let tangent_half_fov = (vertical_fov_rad * 0.5).tan();
    let minimum_distance = focal_body_radius / (max_view_fraction * tangent_half_fov);

    let (anchor_body_id, distance, yaw_rad, pitch_rad) = match body.kind {
        BodyKind::RockyMoon | BodyKind::IcyMoon => {
            let parent_body_id = body.parent?;
            let parent_index = presentation
                .bodies
                .iter()
                .position(|parent| parent.body_id == parent_body_id)?;
            let parent_link = presentation.bodies.get(parent_index)?;
            let parent = body_records.get(parent_link.domain_entity).ok()?;
            let orbit = body.orbit?;
            let orbit_blend = if display_scale.mode() == ScaleMode::Physical {
                1.0
            } else {
                0.0
            };
            let parent_relative_orbit = orbit
                .position_at_seconds(parent.mass_kg, body.mass_kg, elapsed_seconds)
                .ok()?;
            let parent_to_moon = display_scale.map_orbital_offset_blended(
                parent_relative_orbit,
                body.kind,
                parent_link.presentation_radius,
                body_link.presentation_radius,
                orbit_blend,
            );
            let parent_radius = display_scale.map_body_radius_blended(
                parent.radius_m,
                parent.kind,
                display_scale.focus_radius_blend(),
            );
            let radial = parent_to_moon.try_normalize().unwrap_or(Vec3::X);
            let side = Vec3::new(-radial.y, radial.x, 0.0)
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let camera_offset_direction = (radial + side).try_normalize().unwrap_or(radial);
            let yaw_rad = camera_offset_direction.x.atan2(-camera_offset_direction.y);
            let pitch_rad = camera_offset_direction.z.asin();
            let view_pose = CameraPose {
                target: Vec3::ZERO,
                yaw_rad,
                pitch_rad,
                distance: 1.0,
            };
            let (screen_right, screen_up) = view_pose.screen_axes();

            // Keep the parent visible while framing the moon itself. The parent offset is
            // projected into the camera plane, so this stays correct for inclined orbits.
            let parent_from_moon = -parent_to_moon;
            let parent_forward_depth = parent_from_moon.dot(-camera_offset_direction);
            let parent_horizontal_offset = parent_from_moon.dot(screen_right).abs();
            let parent_vertical_offset = parent_from_moon.dot(screen_up).abs();
            let half_width_tangent = tangent_half_fov
                * if viewport_size.y > 0.0 {
                    viewport_size.x / viewport_size.y
                } else {
                    1.0
                };
            let required_parent_depth = ((parent_vertical_offset + parent_radius)
                / (max_view_fraction * tangent_half_fov))
                .max(
                    (parent_horizontal_offset + parent_radius)
                        / (max_view_fraction * half_width_tangent),
                );
            let distance = (required_parent_depth - parent_forward_depth)
                .max(minimum_distance)
                .clamp(1.0e-5, 2_000.0);

            (body_id, distance, yaw_rad, pitch_rad)
        }
        BodyKind::Star | BodyKind::RockyPlanet | BodyKind::GasGiant => {
            let distance = (focal_body_radius / (max_view_fraction * tangent_half_fov))
                .max(minimum_distance)
                .clamp(1.0e-5, 2_000.0);
            (
                body_id,
                distance,
                current_pose.yaw_rad,
                current_pose.pitch_rad,
            )
        }
    };

    Some(FocusTarget {
        body_id,
        anchor_body_id,
        target_offset: Vec3::ZERO,
        yaw_rad,
        pitch_rad,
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

#[allow(clippy::too_many_arguments)]
fn animate_system_scene(
    clock: Res<SandboxClock>,
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    mut presentation: ResMut<PresentationState>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    body_records: Query<&BodyRecord>,
    mut render_proxies: Query<(&RenderProxy, &mut Transform), Without<Gizmo>>,
    mut gizmos: Gizmos,
) {
    presentation.display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.system_pan_radius = 0.0;
    let camera_position = navigation.pose.transform().translation;
    let view_direction = (navigation.pose.target - camera_position)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Y);
    let tan_half_fov = (std::f32::consts::FRAC_PI_4 * 0.5).tan();
    let focused_body_id = matches!(
        navigation.mode,
        NavigationMode::Focusing | NavigationMode::Focused
    )
    .then_some(navigation.selected_body)
    .flatten();
    let focused_parent_id = focused_body_id.and_then(|body_id| {
        let body_link = presentation
            .bodies
            .iter()
            .find(|body| body.body_id == body_id)?;
        let body = body_records.get(body_link.domain_entity).ok()?;
        matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
            .then_some(body.parent)
            .flatten()
    });

    for index in 0..presentation.bodies.len() {
        let body_link = presentation.bodies[index].clone();
        let parent_display_position = body_link
            .parent_index
            .and_then(|parent_index| presentation.display_positions.get(parent_index).copied())
            .unwrap_or(Vec3::ZERO);
        let parent_physical_position_m = body_link
            .parent_index
            .and_then(|parent_index| presentation.physical_positions_m.get(parent_index).copied())
            .unwrap_or(DVec3::ZERO);
        let Ok(body) = body_records.get(body_link.domain_entity) else {
            presentation.display_positions.push(parent_display_position);
            presentation
                .physical_positions_m
                .push(parent_physical_position_m);
            presentation
                .display_radii
                .push(body_link.presentation_radius);
            let parent_bound = body_link
                .parent_index
                .and_then(|parent_index| presentation.orbit_bounds.get(parent_index).copied())
                .unwrap_or(0.0);
            let bound = parent_bound + body_link.presentation_radius;
            presentation.orbit_bounds.push(bound);
            presentation.system_pan_radius = presentation.system_pan_radius.max(bound);
            continue;
        };

        let is_moon = matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon);
        let preserves_focused_moon_context = display_scale.mode() == ScaleMode::Adaptive
            && is_moon
            && (focused_body_id == Some(body_link.body_id)
                || focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id)));
        let body_orbit_blend = if preserves_focused_moon_context {
            0.0
        } else {
            display_scale.blend()
        };

        let (display_position, physical_position_m) =
            if let (Some(parent_index), Some(orbit)) = (body_link.parent_index, body.orbit) {
                let parent = &presentation.bodies[parent_index];
                if let Ok(parent_body) = body_records.get(parent.domain_entity) {
                    match orbit.position_at_seconds(
                        parent_body.mass_kg,
                        body.mass_kg,
                        clock.elapsed_seconds(),
                    ) {
                        Ok(local_position_m) => (
                            parent_display_position
                                + display_scale.map_orbital_offset_blended(
                                    local_position_m,
                                    body_link.kind,
                                    parent.presentation_radius,
                                    body_link.presentation_radius,
                                    body_orbit_blend,
                                ),
                            parent_physical_position_m
                                + DVec3::new(
                                    local_position_m.x_m,
                                    local_position_m.y_m,
                                    local_position_m.z_m,
                                ),
                        ),
                        Err(error) => {
                            error!(
                                "could not evaluate orbit for {}: {error}",
                                body_link.body_id
                            );
                            (parent_display_position, parent_physical_position_m)
                        }
                    }
                } else {
                    (parent_display_position, parent_physical_position_m)
                }
            } else {
                (Vec3::ZERO, DVec3::ZERO)
            };
        let holds_adaptive_context = display_scale.mode() == ScaleMode::Adaptive
            && (focused_body_id == Some(body_link.body_id)
                || focused_parent_id == Some(body_link.body_id)
                || (is_moon
                    && focused_body_id.is_some_and(|focused_id| body.parent == Some(focused_id))));
        let radius_blend = if holds_adaptive_context {
            0.0
        } else {
            display_scale.body_radius_blend(
                display_position,
                camera_position,
                view_direction,
                tan_half_fov,
            )
        };
        let display_radius =
            display_scale.map_body_radius_blended(body.radius_m, body_link.kind, radius_blend);
        presentation.display_positions.push(display_position);
        presentation.display_radii.push(display_radius);
        presentation.physical_positions_m.push(physical_position_m);

        let physical_center =
            (physical_position_m / DisplayScale::METERS_PER_DISPLAY_UNIT).as_vec3();
        let physical_radius =
            (body_link.physical_radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32;
        let physical_per_display_unit = physical_radius / display_radius;
        let physical_offset = physical_center - display_position * physical_per_display_unit;
        let position_transform = Vec4::new(
            physical_per_display_unit,
            physical_offset.x,
            physical_offset.y,
            physical_offset.z,
        );
        if materials
            .get(&body_link.material)
            .is_some_and(|material| material.extension.position_transform != position_transform)
            && let Some(mut material) = materials.get_mut(&body_link.material)
        {
            material.extension.position_transform = position_transform;
        }

        let parent_bound = body_link
            .parent_index
            .and_then(|parent_index| presentation.orbit_bounds.get(parent_index).copied())
            .unwrap_or(0.0);
        let local_orbit_bound = body.orbit.map_or(0.0, |orbit| {
            let apoapsis = OrbitalPosition {
                x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
                y_m: 0.0,
                z_m: 0.0,
            };
            let (parent_radius, body_radius) = body_link
                .parent_index
                .map(|parent_index| {
                    (
                        presentation.bodies[parent_index].presentation_radius,
                        body_link.presentation_radius,
                    )
                })
                .unwrap_or((0.0, body_link.presentation_radius));
            display_scale
                .map_orbital_offset_blended(
                    apoapsis,
                    body_link.kind,
                    parent_radius,
                    body_radius,
                    body_orbit_blend,
                )
                .length()
        });
        let orbit_bound = parent_bound + local_orbit_bound + display_radius;
        presentation.orbit_bounds.push(orbit_bound);
        presentation.system_pan_radius = presentation.system_pan_radius.max(orbit_bound);

        if let Ok((proxy, mut transform)) = render_proxies.get_mut(body_link.proxy_entity) {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            transform.translation = display_position;
            transform.scale = Vec3::splat(display_radius);
        }

        if let Some(orbit) = body.orbit {
            let (parent_presentation_radius, parent_position) = body_link
                .parent_index
                .map(|parent_index| {
                    (
                        presentation.bodies[parent_index].presentation_radius,
                        presentation.display_positions[parent_index],
                    )
                })
                .unwrap_or((0.0, Vec3::ZERO));
            gizmos.linestrip(
                orbit_path_points(
                    orbit,
                    *display_scale,
                    body_link.kind,
                    parent_presentation_radius,
                    body_link.presentation_radius,
                    body_orbit_blend,
                )
                .map(|point| parent_position + point),
                orbit_color(body_link.kind),
            );
        }
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct SolarMappedLighting {
    #[uniform(100)]
    position_transform: Vec4,
}

impl MaterialExtension for SolarMappedLighting {
    fn fragment_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }
}

fn body_material_for_kind(kind: BodyKind) -> StandardMaterial {
    let mut material = match kind {
        BodyKind::Star => StandardMaterial {
            base_color: Color::srgb(1.0, 0.65, 0.24),
            emissive: LinearRgba::rgb(4.0, 1.7, 0.45),
            ..default()
        },
        BodyKind::RockyPlanet => StandardMaterial::from(Color::srgb(0.21, 0.48, 0.76)),
        BodyKind::GasGiant => StandardMaterial::from(Color::srgb(0.78, 0.47, 0.25)),
        BodyKind::RockyMoon => StandardMaterial::from(Color::srgb(0.57, 0.59, 0.63)),
        BodyKind::IcyMoon => StandardMaterial::from(Color::srgb(0.62, 0.82, 0.91)),
    };
    // The lighting extension operates on physicalized positions in its forward fragment shader.
    material.opaque_render_method = OpaqueRendererMethod::Forward;
    material
}

fn solar_luminous_power_lm(star_mass_kg: f64) -> f32 {
    let luminosity_ratio = (star_mass_kg / SOLAR_MASS_KG).powf(SOLAR_LUMINOSITY_MASS_EXPONENT);
    let astronomical_unit_display_units =
        ASTRONOMICAL_UNIT_M / DisplayScale::METERS_PER_DISPLAY_UNIT;
    (SOLAR_ILLUMINANCE_AT_ONE_AU_LUX
        * 4.0
        * std::f64::consts::PI
        * astronomical_unit_display_units.powi(2)
        * luminosity_ratio) as f32
}

fn orbit_path_points(
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
    blend: f32,
) -> impl Iterator<Item = Vec3> {
    (0..=ORBIT_LINE_SEGMENTS).map(move |step| {
        let mean_anomaly = orbit.mean_anomaly_at_epoch_rad
            + std::f64::consts::TAU * step as f64 / ORBIT_LINE_SEGMENTS as f64;
        let position = orbit
            .position_at_mean_anomaly(mean_anomaly)
            .unwrap_or(OrbitalPosition::ZERO);
        display_scale.map_orbital_offset_blended(
            position,
            body_kind,
            parent_display_radius,
            body_display_radius,
            blend,
        )
    })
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
