use std::time::Instant;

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
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyRecord, GeneratedSystem, GeneratedSystemMetadata,
    OrbitalFrameId, OrbitalFrameRecord, OrbitalPosition, SOLAR_LUMINOSITY_W, SandboxClock,
    generate_system,
};

use super::actions::{ActionQueue, GameAction, MAX_ACTIONS_PER_FRAME};
use super::navigation::{
    CameraPose, FocusTarget, NavigationMode, NavigationState, PickCandidate, PickRay, pick_body,
};
use super::{DisplayScale, ScaleMode};

const ORBIT_LINE_SEGMENTS: usize = 64;
const SOLAR_ILLUMINANCE_AT_ONE_AU_LUX: f64 = 127_000.0;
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
        .init_resource::<PendingSystemReplacement>()
        .init_resource::<RegenerationDiagnostics>()
        .add_plugins(MaterialPlugin::<SolarMappedMaterial>::default())
        .add_systems(Startup, spawn_system_scene)
        .add_systems(
            Update,
            (
                advance_sandbox_clock,
                process_navigation_input,
                process_game_actions,
                apply_pending_regeneration,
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

#[derive(Component)]
struct StarLight {
    body_id: BodyId,
}

#[derive(Resource)]
struct SharedSphereMesh(Handle<Mesh>);

#[derive(Resource, Default)]
struct PendingSystemReplacement(Option<PendingReplacement>);

struct PendingReplacement {
    system: GeneratedSystem,
    action: GameAction,
    #[cfg(feature = "dev-control")]
    request_id: Option<String>,
}

#[derive(Resource, Default)]
pub(super) struct RegenerationDiagnostics {
    pub(super) generation_ms: Option<f64>,
    pub(super) replacement_ms: Option<f64>,
    pub(super) previous_body_count: usize,
    pub(super) current_body_count: usize,
    pub(super) previous_frame_count: usize,
    pub(super) current_frame_count: usize,
    pub(super) reclaimed_material_count: usize,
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
    pub(super) parent_frame_index: Option<usize>,
    material: Handle<SolarMappedMaterial>,
}

#[derive(Clone)]
pub(super) struct PresentationFrame {
    pub(super) id: OrbitalFrameId,
    pub(super) domain_entity: Entity,
    pub(super) parent_frame_index: Option<usize>,
}

#[derive(Resource, Default)]
pub(super) struct PresentationState {
    pub(super) bodies: Vec<PresentationBody>,
    pub(super) frames: Vec<PresentationFrame>,
    pub(super) display_positions: Vec<Vec3>,
    pub(super) display_radii: Vec<f32>,
    pub(super) physical_positions_m: Vec<DVec3>,
    frame_display_positions: Vec<Vec3>,
    pub(super) frame_physical_positions_m: Vec<DVec3>,
    frame_orbit_bounds: Vec<f32>,
    orbit_bounds: Vec<f32>,
    system_pan_radius: f32,
}

fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    frame_records: Query<(Entity, &OrbitalFrameRecord)>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
) {
    let sphere_mesh = meshes.add(Sphere::new(1.0).mesh().ico(4).expect("valid icosphere"));
    commands.insert_resource(SharedSphereMesh(sphere_mesh.clone()));
    let bodies = body_records
        .iter()
        .map(|(entity, record)| (entity, record.clone()))
        .collect();
    let frames = frame_records
        .iter()
        .map(|(entity, record)| (entity, *record))
        .collect();
    populate_presentation(
        &mut commands,
        &sphere_mesh,
        bodies,
        frames,
        *display_scale,
        &mut materials,
        &mut presentation,
    );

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
}

fn populate_presentation(
    commands: &mut Commands,
    sphere_mesh: &Handle<Mesh>,
    mut bodies: Vec<(Entity, BodyRecord)>,
    mut frames: Vec<(Entity, OrbitalFrameRecord)>,
    display_scale: DisplayScale,
    materials: &mut Assets<SolarMappedMaterial>,
    presentation: &mut PresentationState,
) {
    *presentation = PresentationState::default();
    bodies.sort_by_key(|(_, record)| record.id);
    frames.sort_by_key(|(_, record)| record.id);

    for (domain_entity, frame) in frames {
        let parent_frame_index = frame.parent_frame.and_then(|parent_id| {
            presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == parent_id)
        });
        presentation.frames.push(PresentationFrame {
            id: frame.id,
            domain_entity,
            parent_frame_index,
        });
    }
    presentation.bodies.reserve(bodies.len());
    presentation.display_positions.reserve(bodies.len());
    presentation.display_radii.reserve(bodies.len());
    presentation.physical_positions_m.reserve(bodies.len());
    presentation.orbit_bounds.reserve(bodies.len());

    for (domain_entity, record) in bodies {
        let parent_index = record.parent.and_then(|parent_id| {
            presentation
                .bodies
                .iter()
                .position(|candidate| candidate.body_id == parent_id)
        });
        let parent_frame_index = record.parent_frame.and_then(|parent_id| {
            presentation
                .frames
                .iter()
                .position(|candidate| candidate.id == parent_id)
        });
        let presentation_radius =
            display_scale.map_body_radius_blended(record.radius_m, record.kind, 0.0);
        let material = materials.add(SolarMappedMaterial {
            base: body_material_for_kind(record.kind),
            extension: SolarMappedLighting {
                position_transform: Vec4::new(1.0, 0.0, 0.0, 0.0),
            },
        });
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {}", record.id)),
                RenderProxy { body_id: record.id },
                Mesh3d(sphere_mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_scale(Vec3::splat(presentation_radius)),
            ))
            .id();
        presentation.bodies.push(PresentationBody {
            body_id: record.id,
            kind: record.kind,
            presentation_radius,
            domain_entity,
            proxy_entity,
            parent_index,
            parent_frame_index,
            material,
        });
        if record.kind == BodyKind::Star {
            commands.spawn((
                StarLight { body_id: record.id },
                PointLight {
                    color: Color::WHITE,
                    intensity: solar_luminous_power_lm(
                        record.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W),
                    ),
                    range: 4_096.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::default(),
            ));
        }
    }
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
    system_metadata: Res<'w, GeneratedSystemMetadata>,
    pending_replacement: ResMut<'w, PendingSystemReplacement>,
    diagnostics: ResMut<'w, RegenerationDiagnostics>,
    body_records: ParamSet<
        'w,
        's,
        (
            Query<'w, 's, &'static BodyRecord>,
            Query<'w, 's, &'static mut BodyRecord>,
        ),
    >,
    frame_records: ParamSet<
        'w,
        's,
        (
            Query<'w, 's, &'static OrbitalFrameRecord>,
            Query<'w, 's, &'static mut OrbitalFrameRecord>,
        ),
    >,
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
        system_metadata,
        mut pending_replacement,
        mut diagnostics,
        mut body_records,
        mut frame_records,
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
        let mut defer_completion = false;
        let result = if let GameAction::RegenerateSystem { seed, config } = command.action {
            if pending_replacement.0.is_some() {
                Err("a system regeneration is already pending".to_owned())
            } else {
                let generation_start = Instant::now();
                let generated = generate_system(system_metadata.id, seed, &config);
                diagnostics.generation_ms =
                    Some(generation_start.elapsed().as_secs_f64() * 1_000.0);
                match generated {
                    Ok(system) => {
                        pending_replacement.0 = Some(PendingReplacement {
                            system,
                            action: command.action,
                            #[cfg(feature = "dev-control")]
                            request_id: command.request_id.clone(),
                        });
                        defer_completion = true;
                        Ok(())
                    }
                    Err(error) => Err(format!("system generation failed: {error}")),
                }
            }
        } else if is_body_edit_action(command.action) {
            let mut body_records = body_records.p1();
            let mut frame_records = frame_records.p1();
            apply_body_edit(
                command.action,
                &mut body_records,
                &mut frame_records,
                &presentation,
            )
        } else {
            let body_records = body_records.p0();
            apply_game_action(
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
            )
        };
        if let Err(message) = &result {
            warn!("game action rejected: {message}");
        }
        #[cfg(feature = "dev-control")]
        if !defer_completion {
            actions.complete(command.request_id, command.action, result);
        }

        #[cfg(not(feature = "dev-control"))]
        let _ = result;
        if defer_completion {
            break;
        }
    }

    display_scale.advance(time.delta_secs(), navigation.pose.distance);
}

fn apply_pending_regeneration(
    mut commands: Commands,
    mut pending: ResMut<PendingSystemReplacement>,
    mut presentation: ResMut<PresentationState>,
    mut metadata: ResMut<GeneratedSystemMetadata>,
    mut navigation: ResMut<NavigationState>,
    display_scale: Res<DisplayScale>,
    mut diagnostics: ResMut<RegenerationDiagnostics>,
    sphere_mesh: Res<SharedSphereMesh>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    star_lights: Query<Entity, With<StarLight>>,
    #[cfg(feature = "dev-control")] mut actions: ResMut<ActionQueue>,
    #[cfg(not(feature = "dev-control"))] _actions: ResMut<ActionQueue>,
) {
    let Some(replacement) = pending.0.take() else {
        return;
    };
    let replacement_start = Instant::now();
    diagnostics.previous_body_count = presentation.bodies.len();
    diagnostics.previous_frame_count = presentation.frames.len();
    diagnostics.reclaimed_material_count = presentation.bodies.len();

    for body in &presentation.bodies {
        commands.entity(body.domain_entity).despawn();
        commands.entity(body.proxy_entity).despawn();
        materials.remove(body.material.id());
    }
    for frame in &presentation.frames {
        commands.entity(frame.domain_entity).despawn();
    }
    for entity in &star_lights {
        commands.entity(entity).despawn();
    }

    let system = replacement.system;
    *metadata = GeneratedSystemMetadata {
        id: system.id,
        seed: system.seed,
        generator_version: system.generator_version,
        config: system.config,
        resolved_config: system.resolved_config,
        frame_ids: system.frames.iter().map(|frame| frame.id).collect(),
    };
    let frames = system
        .frames
        .into_iter()
        .map(|frame| (commands.spawn(frame).id(), frame))
        .collect();
    let bodies = system
        .bodies
        .into_iter()
        .map(|body| {
            let entity = commands.spawn(body.clone()).id();
            (entity, body)
        })
        .collect();
    populate_presentation(
        &mut commands,
        &sphere_mesh.0,
        bodies,
        frames,
        *display_scale,
        &mut materials,
        &mut presentation,
    );
    diagnostics.current_body_count = presentation.bodies.len();
    diagnostics.current_frame_count = presentation.frames.len();
    diagnostics.replacement_ms = Some(replacement_start.elapsed().as_secs_f64() * 1_000.0);
    info!(
        "regenerated system {} with seed {}: {} bodies, {} orbital frames; generation {:.3} ms, replacement {:.3} ms",
        metadata.id.0,
        metadata.seed,
        diagnostics.current_body_count,
        diagnostics.current_frame_count,
        diagnostics.generation_ms.unwrap_or_default(),
        diagnostics.replacement_ms.unwrap_or_default(),
    );
    *navigation = NavigationState::default();

    #[cfg(feature = "dev-control")]
    actions.complete(replacement.request_id, replacement.action, Ok(()));

    #[cfg(not(feature = "dev-control"))]
    let _ = replacement.action;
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
        GameAction::SetBodyMass { .. }
        | GameAction::SetBodyRadius { .. }
        | GameAction::SetStarLuminosity { .. }
        | GameAction::SetBodySpin { .. }
        | GameAction::SetBodyOrbit { .. }
        | GameAction::SetFrameOrbit { .. }
        | GameAction::SetFramePairOrbit { .. }
        | GameAction::RegenerateSystem { .. } => {
            return Err("physical edits must use the body-edit action handler".to_owned());
        }
    }
    Ok(())
}

fn is_body_edit_action(action: GameAction) -> bool {
    matches!(
        action,
        GameAction::SetBodyMass { .. }
            | GameAction::SetBodyRadius { .. }
            | GameAction::SetStarLuminosity { .. }
            | GameAction::SetBodySpin { .. }
            | GameAction::SetBodyOrbit { .. }
            | GameAction::SetFrameOrbit { .. }
            | GameAction::SetFramePairOrbit { .. }
    )
}

fn apply_body_edit(
    action: GameAction,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
) -> Result<(), String> {
    action.validate()?;
    if let GameAction::SetFramePairOrbit { frame_id, orbit } = action {
        let mut body_values: Vec<_> = body_records.iter().map(|body| body.clone()).collect();
        body_values.sort_by_key(|body| body.id);
        let mut frame_values: Vec<_> = frame_records.iter().map(|frame| *frame).collect();
        frame_values.sort_by_key(|frame| frame.id);
        let frame_index = frame_values
            .iter()
            .position(|frame| frame.id == frame_id)
            .ok_or_else(|| {
                format!("orbital frame {frame_id} does not exist in the current system")
            })?;
        if frame_values[frame_index].relative_orbit.is_none() {
            return Err(format!(
                "orbital frame {frame_id} has no two-child pair orbit"
            ));
        }
        let children = frame_pair_children(frame_id, &body_values, &frame_values);
        if children.len() != 2 {
            return Err(format!(
                "orbital frame {frame_id} does not have exactly two pair members"
            ));
        }
        let first_mass = child_mass(children[0], &body_values, &frame_values);
        let second_mass = child_mass(children[1], &body_values, &frame_values);
        let (first_orbit, second_orbit) = split_barycentric_pair(orbit, first_mass, second_mass)?;
        set_child_orbit(
            children[0],
            first_orbit,
            &mut body_values,
            &mut frame_values,
        );
        set_child_orbit(
            children[1],
            second_orbit,
            &mut body_values,
            &mut frame_values,
        );
        frame_values[frame_index].relative_orbit = Some(orbit);
        frame_values[frame_index].relative_orbit_is_override = true;
        validate_physical_records(&body_values, &frame_values)?;
        write_back_physical_records(
            body_values,
            frame_values,
            body_records,
            frame_records,
            presentation,
        );
        return Ok(());
    }
    if let GameAction::SetFrameOrbit { frame_id, orbit } = action {
        let mut frame_values: Vec<_> = frame_records.iter().map(|frame| *frame).collect();
        frame_values.sort_by_key(|frame| frame.id);
        let frame_index = frame_values
            .iter()
            .position(|frame| frame.id == frame_id)
            .ok_or_else(|| {
                format!("orbital frame {frame_id} does not exist in the current system")
            })?;
        if frame_values[frame_index].parent_frame.is_none() {
            return Err(format!(
                "root orbital frame {frame_id} has no orbit to edit"
            ));
        }
        frame_values[frame_index].orbit = Some(orbit);
        frame_values[frame_index].orbit_is_override = true;
        for frame in &frame_values {
            if !frame.mass_kg.is_finite()
                || frame.mass_kg <= 0.0
                || frame
                    .relative_orbit
                    .is_some_and(|candidate| !candidate.is_valid())
                || frame.orbit.is_some_and(|candidate| !candidate.is_valid())
            {
                return Err(format!(
                    "edit would leave invalid orbital frame {}",
                    frame.id
                ));
            }
        }
        for updated in frame_values {
            if let Some(link) = presentation
                .frames
                .iter()
                .find(|link| link.id == updated.id)
                && let Ok(mut frame) = frame_records.get_mut(link.domain_entity)
            {
                *frame = updated;
            }
        }
        return Ok(());
    }
    let body_id = match action {
        GameAction::SetBodyMass { body_id, .. }
        | GameAction::SetBodyRadius { body_id, .. }
        | GameAction::SetStarLuminosity { body_id, .. }
        | GameAction::SetBodySpin { body_id, .. }
        | GameAction::SetBodyOrbit { body_id, .. } => body_id,
        _ => return Err("action is not a physical body edit".to_owned()),
    };
    if !presentation
        .bodies
        .iter()
        .any(|body| body.body_id == body_id)
    {
        return Err(format!(
            "body {body_id} does not exist in the current scene"
        ));
    }
    let mut body_values: Vec<_> = body_records.iter().map(|body| body.clone()).collect();
    body_values.sort_by_key(|body| body.id);
    let body_index = body_values
        .iter()
        .position(|body| body.id == body_id)
        .ok_or_else(|| format!("body {body_id} does not exist in the current system"))?;
    let mut frame_values: Vec<_> = frame_records.iter().map(|frame| *frame).collect();
    frame_values.sort_by_key(|frame| frame.id);

    match action {
        GameAction::SetBodyMass { mass_kg, .. } => {
            let body = &mut body_values[body_index];
            let mass_log_ratio = mass_kg.ln() - body.mass_kg.ln();
            body.mass_kg = mass_kg;
            body.mass_is_override = true;
            if body.kind == BodyKind::Star {
                if !body.radius_is_override {
                    body.radius_m *= (0.8 * mass_log_ratio).exp();
                }
                if !body.luminosity_is_override {
                    body.luminosity_w = body
                        .luminosity_w
                        .map(|luminosity| luminosity * (3.5 * mass_log_ratio).exp());
                }
            }
            if !body.surface_gravity_m_s2().is_finite() || body.surface_gravity_m_s2() <= 0.0 {
                return Err("mass edit would make surface gravity non-finite".to_owned());
            }

            for frame_index in (0..frame_values.len()).rev() {
                let frame_id = frame_values[frame_index].id;
                let children = frame_pair_children(frame_id, &body_values, &frame_values);
                if children.is_empty() {
                    continue;
                }
                let new_total = children
                    .iter()
                    .map(|child| match *child {
                        FrameChild::Body(index) => body_values[index].mass_kg,
                        FrameChild::Frame(index) => frame_values[index].mass_kg,
                    })
                    .sum::<f64>();
                if !new_total.is_finite() || new_total <= 0.0 {
                    return Err(format!(
                        "mass edit would invalidate orbital frame {frame_id}"
                    ));
                }
                frame_values[frame_index].mass_kg = new_total;

                if children.len() == 2 {
                    let first = children[0];
                    let second = children[1];
                    let first_override =
                        child_orbit_is_override(first, &body_values, &frame_values);
                    let second_override =
                        child_orbit_is_override(second, &body_values, &frame_values);
                    if let Some(relative_orbit) = frame_values[frame_index].relative_orbit {
                        let first_new_mass = child_mass(first, &body_values, &frame_values);
                        let second_new_mass = child_mass(second, &body_values, &frame_values);
                        let (first_updated, second_updated) = split_barycentric_pair(
                            relative_orbit,
                            first_new_mass,
                            second_new_mass,
                        )?;
                        if !first_override {
                            set_child_orbit(
                                first,
                                first_updated,
                                &mut body_values,
                                &mut frame_values,
                            );
                        }
                        if !second_override {
                            set_child_orbit(
                                second,
                                second_updated,
                                &mut body_values,
                                &mut frame_values,
                            );
                        }
                    }
                }
            }
        }
        GameAction::SetBodyRadius { radius_m, .. } => {
            let body = &mut body_values[body_index];
            body.radius_m = radius_m;
            body.radius_is_override = true;
            if !body.surface_gravity_m_s2().is_finite() || body.surface_gravity_m_s2() <= 0.0 {
                return Err("radius edit would make surface gravity non-finite".to_owned());
            }
        }
        GameAction::SetStarLuminosity { luminosity_w, .. } => {
            let body = &mut body_values[body_index];
            if body.kind != BodyKind::Star {
                return Err(format!("body {body_id} is not a star"));
            }
            if !solar_luminous_power_lm(luminosity_w).is_finite() {
                return Err("luminosity is outside the renderer's finite range".to_owned());
            }
            body.luminosity_w = Some(luminosity_w);
            body.luminosity_is_override = true;
        }
        GameAction::SetBodySpin { spin, .. } => {
            body_values[body_index].spin = spin;
            body_values[body_index].spin_is_override = true;
        }
        GameAction::SetBodyOrbit { orbit, .. } => {
            if body_values[body_index].orbit.is_none() {
                return Err(format!("body {body_id} has no orbit to edit"));
            }
            body_values[body_index].orbit = Some(orbit);
            body_values[body_index].orbit_is_override = true;
        }
        GameAction::SetFrameOrbit { .. }
        | GameAction::SetFramePairOrbit { .. }
        | GameAction::RegenerateSystem { .. } => {
            return Err("action is not a body property edit".to_owned());
        }
        _ => return Err("action is not a physical body edit".to_owned()),
    }

    validate_physical_records(&body_values, &frame_values)?;
    write_back_physical_records(
        body_values,
        frame_values,
        body_records,
        frame_records,
        presentation,
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum FrameChild {
    Body(usize),
    Frame(usize),
}

fn frame_pair_children(
    frame_id: OrbitalFrameId,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Vec<FrameChild> {
    let mut children = Vec::with_capacity(2);
    children.extend(
        frames
            .iter()
            .enumerate()
            .filter(|(_, frame)| frame.parent_frame == Some(frame_id))
            .map(|(index, _)| FrameChild::Frame(index)),
    );
    children.extend(
        bodies
            .iter()
            .enumerate()
            .filter(|(_, body)| body.kind == BodyKind::Star && body.parent_frame == Some(frame_id))
            .map(|(index, _)| FrameChild::Body(index)),
    );
    children
}

fn child_orbit_is_override(
    child: FrameChild,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> bool {
    match child {
        FrameChild::Body(index) => bodies[index].orbit_is_override,
        FrameChild::Frame(index) => frames[index].orbit_is_override,
    }
}

fn child_mass(child: FrameChild, bodies: &[BodyRecord], frames: &[OrbitalFrameRecord]) -> f64 {
    match child {
        FrameChild::Body(index) => bodies[index].mass_kg,
        FrameChild::Frame(index) => frames[index].mass_kg,
    }
}

fn set_child_orbit(
    child: FrameChild,
    orbit: OrbitElements,
    bodies: &mut [BodyRecord],
    frames: &mut [OrbitalFrameRecord],
) {
    match child {
        FrameChild::Body(index) => {
            bodies[index].orbit = Some(orbit);
            bodies[index].orbit_is_override = false;
        }
        FrameChild::Frame(index) => {
            frames[index].orbit = Some(orbit);
            frames[index].orbit_is_override = false;
        }
    }
}

fn split_barycentric_pair(
    relative_orbit: OrbitElements,
    first_mass_kg: f64,
    second_mass_kg: f64,
) -> Result<(OrbitElements, OrbitElements), String> {
    let total_mass_kg = first_mass_kg + second_mass_kg;
    let mean_motion_rad_s = relative_orbit.mean_motion_for_total_mass(total_mass_kg);
    if !relative_orbit.is_valid()
        || !first_mass_kg.is_finite()
        || first_mass_kg <= 0.0
        || !second_mass_kg.is_finite()
        || second_mass_kg <= 0.0
        || !total_mass_kg.is_finite()
        || !mean_motion_rad_s.is_finite()
        || !(crate::universe::MIN_AUTHORED_ORBITAL_RATE_RAD_S
            ..=crate::universe::MAX_AUTHORED_ORBITAL_RATE_RAD_S)
            .contains(&mean_motion_rad_s)
    {
        return Err("pair orbit or member masses are invalid".to_owned());
    }
    let mut first = relative_orbit;
    first.semi_major_axis_m *= second_mass_kg / total_mass_kg;
    first.argument_of_periapsis_rad =
        (first.argument_of_periapsis_rad + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU);
    first.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    let mut second = relative_orbit;
    second.semi_major_axis_m *= first_mass_kg / total_mass_kg;
    second.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    if !first.is_valid() || !second.is_valid() {
        return Err("pair mass ratio produces an unsupported barycentric offset".to_owned());
    }
    Ok((first, second))
}

fn validate_physical_records(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<(), String> {
    for body in bodies {
        if !body.mass_kg.is_finite()
            || body.mass_kg <= 0.0
            || body.mass_kg > crate::universe::MAX_BODY_MASS_KG
            || !body.radius_m.is_finite()
            || !(crate::universe::MIN_BODY_RADIUS_M..=crate::universe::MAX_BODY_RADIUS_M)
                .contains(&body.radius_m)
            || !body.surface_gravity_m_s2().is_finite()
            || body.surface_gravity_m_s2() <= 0.0
            || body
                .luminosity_w
                .is_some_and(|value| !value.is_finite() || value <= 0.0)
            || !body.spin.is_valid()
            || body.orbit.is_some_and(|orbit| !orbit.is_valid())
        {
            return Err("edit would leave invalid or numerically unsafe body data".to_owned());
        }
    }

    for frame in frames {
        if !frame.mass_kg.is_finite()
            || frame.mass_kg <= 0.0
            || frame.relative_orbit.is_some_and(|orbit| !orbit.is_valid())
            || frame.orbit.is_some_and(|orbit| !orbit.is_valid())
        {
            return Err(format!(
                "edit would leave invalid orbital frame {}",
                frame.id
            ));
        }
        if frame.relative_orbit.is_some() {
            let children = frame_pair_children(frame.id, bodies, frames);
            if children.len() != 2 {
                return Err(format!(
                    "edit would leave orbital frame {} without its two-child pair",
                    frame.id
                ));
            }
            let child_mass_kg = children
                .iter()
                .map(|child| child_mass(*child, bodies, frames))
                .sum::<f64>();
            if !child_mass_kg.is_finite()
                || ((child_mass_kg - frame.mass_kg) / frame.mass_kg).abs() > 1.0e-12
            {
                return Err(format!(
                    "edit would desynchronize orbital frame {} mass",
                    frame.id
                ));
            }
        }
    }
    Ok(())
}

fn write_back_physical_records(
    bodies: Vec<BodyRecord>,
    frames: Vec<OrbitalFrameRecord>,
    body_records: &mut Query<&mut BodyRecord>,
    frame_records: &mut Query<&mut OrbitalFrameRecord>,
    presentation: &PresentationState,
) {
    for updated in bodies {
        if let Some(link) = presentation
            .bodies
            .iter()
            .find(|link| link.body_id == updated.id)
            && let Ok(mut body) = body_records.get_mut(link.domain_entity)
        {
            *body = updated;
        }
    }
    for updated in frames {
        if let Some(link) = presentation
            .frames
            .iter()
            .find(|link| link.id == updated.id)
            && let Ok(mut frame) = frame_records.get_mut(link.domain_entity)
        {
            *frame = updated;
        }
    }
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
    frame_records: Query<&OrbitalFrameRecord>,
    mut render_proxies: Query<(&RenderProxy, &mut Transform), (Without<Gizmo>, Without<StarLight>)>,
    mut star_lights: Query<(&StarLight, &mut Transform, &mut PointLight)>,
    mut gizmos: Gizmos,
) {
    presentation.display_positions.clear();
    presentation.display_radii.clear();
    presentation.physical_positions_m.clear();
    presentation.orbit_bounds.clear();
    presentation.frame_display_positions.clear();
    presentation.frame_physical_positions_m.clear();
    presentation.frame_orbit_bounds.clear();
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

    for index in 0..presentation.frames.len() {
        let frame_link = presentation.frames[index].clone();
        let parent_display = frame_link
            .parent_frame_index
            .and_then(|parent| presentation.frame_display_positions.get(parent).copied())
            .unwrap_or(Vec3::ZERO);
        let parent_physical = frame_link
            .parent_frame_index
            .and_then(|parent| presentation.frame_physical_positions_m.get(parent).copied())
            .unwrap_or(DVec3::ZERO);
        let Ok(frame) = frame_records.get(frame_link.domain_entity) else {
            presentation.frame_display_positions.push(parent_display);
            presentation
                .frame_physical_positions_m
                .push(parent_physical);
            presentation.frame_orbit_bounds.push(0.0);
            continue;
        };
        let (display_position, physical_position) = if let (Some(parent_index), Some(orbit)) =
            (frame_link.parent_frame_index, frame.orbit)
        {
            let parent_frame = &presentation.frames[parent_index];
            let Ok(parent_record) = frame_records.get(parent_frame.domain_entity) else {
                presentation.frame_display_positions.push(parent_display);
                presentation
                    .frame_physical_positions_m
                    .push(parent_physical);
                presentation.frame_orbit_bounds.push(0.0);
                continue;
            };
            match orbit
                .position_at_seconds_with_total_mass(parent_record.mass_kg, clock.elapsed_seconds())
            {
                Ok(local_position_m) => (
                    parent_display
                        + display_scale.map_orbital_offset_blended(
                            local_position_m,
                            BodyKind::RockyPlanet,
                            0.0,
                            0.0,
                            display_scale.blend(),
                        ),
                    parent_physical
                        + DVec3::new(
                            local_position_m.x_m,
                            local_position_m.y_m,
                            local_position_m.z_m,
                        ),
                ),
                Err(error) => {
                    error!("could not evaluate orbital frame {}: {error}", frame.id);
                    (parent_display, parent_physical)
                }
            }
        } else {
            (Vec3::ZERO, DVec3::ZERO)
        };
        let parent_bound = frame_link
            .parent_frame_index
            .and_then(|parent| presentation.frame_orbit_bounds.get(parent).copied())
            .unwrap_or(0.0);
        let local_bound = frame.orbit.map_or(0.0, |orbit| {
            let apoapsis = OrbitalPosition {
                x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
                y_m: 0.0,
                z_m: 0.0,
            };
            display_scale
                .map_orbital_offset_blended(
                    apoapsis,
                    BodyKind::RockyPlanet,
                    0.0,
                    0.0,
                    display_scale.blend(),
                )
                .length()
        });
        presentation.frame_display_positions.push(display_position);
        presentation
            .frame_physical_positions_m
            .push(physical_position);
        presentation
            .frame_orbit_bounds
            .push(parent_bound + local_bound);
    }

    for index in 0..presentation.bodies.len() {
        let body_link = presentation.bodies[index].clone();
        let parent_display_position = body_link
            .parent_index
            .and_then(|parent_index| presentation.display_positions.get(parent_index).copied())
            .or_else(|| {
                body_link.parent_frame_index.and_then(|parent_index| {
                    presentation
                        .frame_display_positions
                        .get(parent_index)
                        .copied()
                })
            })
            .unwrap_or(Vec3::ZERO);
        let parent_physical_position_m = body_link
            .parent_index
            .and_then(|parent_index| presentation.physical_positions_m.get(parent_index).copied())
            .or_else(|| {
                body_link.parent_frame_index.and_then(|parent_index| {
                    presentation
                        .frame_physical_positions_m
                        .get(parent_index)
                        .copied()
                })
            })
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
                .or_else(|| {
                    body_link.parent_frame_index.and_then(|parent_index| {
                        presentation.frame_orbit_bounds.get(parent_index).copied()
                    })
                })
                .unwrap_or(0.0);
            let bound = parent_bound + body_link.presentation_radius;
            presentation.orbit_bounds.push(bound);
            presentation.system_pan_radius = presentation.system_pan_radius.max(bound);
            continue;
        };

        let presentation_radius =
            display_scale.map_body_radius_blended(body.radius_m, body.kind, 0.0);
        presentation.bodies[index].presentation_radius = presentation_radius;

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

        let (display_position, physical_position_m) = match (
            body_link.parent_index,
            body_link.parent_frame_index,
            body.orbit,
        ) {
            (Some(parent_index), None, Some(orbit)) => {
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
                                    presentation_radius,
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
            }
            (None, Some(frame_index), Some(orbit)) => {
                let frame_link = &presentation.frames[frame_index];
                if let Ok(parent_frame) = frame_records.get(frame_link.domain_entity) {
                    match orbit.position_at_seconds_with_total_mass(
                        parent_frame.mass_kg
                            + if body.kind == BodyKind::Star {
                                0.0
                            } else {
                                body.mass_kg
                            },
                        clock.elapsed_seconds(),
                    ) {
                        Ok(local_position_m) => {
                            let mapping_kind = if body.kind == BodyKind::Star {
                                BodyKind::RockyPlanet
                            } else {
                                body_link.kind
                            };
                            (
                                parent_display_position
                                    + display_scale.map_orbital_offset_blended(
                                        local_position_m,
                                        mapping_kind,
                                        0.0,
                                        presentation_radius,
                                        body_orbit_blend,
                                    ),
                                parent_physical_position_m
                                    + DVec3::new(
                                        local_position_m.x_m,
                                        local_position_m.y_m,
                                        local_position_m.z_m,
                                    ),
                            )
                        }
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
            }
            (None, None, None) => (Vec3::ZERO, DVec3::ZERO),
            _ => {
                error!("invalid orbital parent relation for {}", body_link.body_id);
                (Vec3::ZERO, DVec3::ZERO)
            }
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
        let physical_radius = (body.radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32;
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
            .or_else(|| {
                body_link.parent_frame_index.and_then(|parent_index| {
                    presentation.frame_orbit_bounds.get(parent_index).copied()
                })
            })
            .unwrap_or(0.0);
        let local_orbit_bound = body.orbit.map_or(0.0, |orbit| {
            let apoapsis = OrbitalPosition {
                x_m: orbit.semi_major_axis_m * (1.0 + orbit.eccentricity),
                y_m: 0.0,
                z_m: 0.0,
            };
            let (parent_radius, body_radius, mapping_kind) =
                if let Some(parent_index) = body_link.parent_index {
                    (
                        presentation.bodies[parent_index].presentation_radius,
                        presentation_radius,
                        body_link.kind,
                    )
                } else {
                    (
                        0.0,
                        presentation_radius,
                        if body.kind == BodyKind::Star {
                            BodyKind::RockyPlanet
                        } else {
                            body_link.kind
                        },
                    )
                };
            display_scale
                .map_orbital_offset_blended(
                    apoapsis,
                    mapping_kind,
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
            if let Some(orientation) = body.spin.orientation_at_seconds(clock.elapsed_seconds()) {
                transform.rotation = Quat::from_xyzw(
                    orientation.x as f32,
                    orientation.y as f32,
                    orientation.z as f32,
                    orientation.w as f32,
                );
            }
        }

        if let Some(orbit) = body.orbit {
            let (parent_presentation_radius, parent_position, mapping_kind) =
                if let Some(parent_index) = body_link.parent_index {
                    (
                        presentation.bodies[parent_index].presentation_radius,
                        presentation.display_positions[parent_index],
                        body_link.kind,
                    )
                } else if let Some(parent_frame_index) = body_link.parent_frame_index {
                    (
                        0.0,
                        presentation.frame_display_positions[parent_frame_index],
                        if body.kind == BodyKind::Star {
                            BodyKind::RockyPlanet
                        } else {
                            body_link.kind
                        },
                    )
                } else {
                    (0.0, Vec3::ZERO, body_link.kind)
                };
            gizmos.linestrip(
                orbit_path_points(
                    orbit,
                    *display_scale,
                    mapping_kind,
                    parent_presentation_radius,
                    presentation_radius,
                    body_orbit_blend,
                )
                .map(|point| parent_position + point),
                orbit_color(body_link.kind),
            );
        }
    }

    for (star_light, mut transform, mut light) in &mut star_lights {
        let Some(body_index) = presentation
            .bodies
            .iter()
            .position(|body| body.body_id == star_light.body_id)
        else {
            continue;
        };
        transform.translation = (presentation.physical_positions_m[body_index]
            / DisplayScale::METERS_PER_DISPLAY_UNIT)
            .as_vec3();
        if let Some(record) = presentation
            .bodies
            .get(body_index)
            .and_then(|body| body_records.get(body.domain_entity).ok())
            && let Some(luminosity_w) = record.luminosity_w
        {
            light.intensity = solar_luminous_power_lm(luminosity_w);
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

fn solar_luminous_power_lm(luminosity_w: f64) -> f32 {
    let luminosity_ratio = luminosity_w / SOLAR_LUMINOSITY_W;
    let astronomical_unit_display_units =
        ASTRONOMICAL_UNIT_M / DisplayScale::METERS_PER_DISPLAY_UNIT;
    // Keep even deliberately extreme luminosity overrides finite in the renderer.
    (SOLAR_ILLUMINANCE_AT_ONE_AU_LUX
        * 4.0
        * std::f64::consts::PI
        * astronomical_unit_display_units.powi(2)
        * luminosity_ratio)
        .min(1.0e30) as f32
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
