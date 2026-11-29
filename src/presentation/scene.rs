use std::{collections::HashMap, f64::consts::TAU, time::Instant};

use bevy::asset::RenderAssetUsages;
use bevy::camera::Exposure;
use bevy::ecs::system::SystemParam;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::{
    input::mouse::{MouseMotion, MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel},
    material::OpaqueRendererMethod,
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    window::PrimaryWindow,
};

use crate::universe::OrbitElements;
use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyPath, BodyRecord, DEFAULT_SANDBOX_TIME_SCALE,
    GasGiantAppearanceSettings, GeneratedSystem, GeneratedSystemMetadata, OrbitalFrameId,
    OrbitalFrameRecord, OrbitalPosition, SOLAR_LUMINOSITY_W, SandboxClock, generate_system,
};

use super::actions::{ActionQueue, GameAction, MAX_ACTIONS_PER_FRAME};
use super::navigation::{
    CameraPose, FocusTarget, NavigationMode, NavigationState, PickCandidate, PickRay, pick_body,
};
use super::{DisplayScale, ScaleMode};

const ORBIT_LINE_MIN_SEGMENTS: usize = 64;
const ORBIT_LINE_MAX_SEGMENTS: usize = 512;
const ORBIT_LINE_MAX_SAGITTA_PX: f64 = 0.5;
const SOLAR_ILLUMINANCE_AT_ONE_AU_LUX: f64 = 127_000.0;
const DEFAULT_AMBIENT_COLOR_SRGB: [f32; 3] = [0.25, 0.30, 0.42];
const DEFAULT_AMBIENT_BRIGHTNESS: f32 = 0.8;
const SOLAR_MAPPED_SHADER_PATH: &str = "shaders/solar_mapped_material.wesl";
pub(super) const SURFACE_APPEARANCE_VERSION: u32 = 2;
const GAS_GIANT_APPEARANCE_VERSION: u32 = 22;
// Keep the approved palette, storm and noise traits stable while the new jet
// profile gets its own versioned random stream.
const GAS_GIANT_BASE_APPEARANCE_VERSION: u32 = 19;
const GAS_GIANT_JET_PROFILE_APPEARANCE_VERSION: u32 = 20;
const GAS_GIANT_STYLE_APPEARANCE_VERSION: u32 = 21;
const GAS_GIANT_STORM_DYNAMICS_APPEARANCE_VERSION: u32 = 21;
const GAS_GIANT_MAJOR_STORM_PROBABILITY: f32 = 0.20;
const DEFAULT_SCENARIO_SYSTEM_ID: u64 = 1;
const DEFAULT_SCENARIO_SEED: u64 = 42;
const DEFAULT_JOVIAN_PLANET_INDEX: u8 = 1;
const GAS_GIANT_RETROGRADE_JET_PROBABILITY: f32 = 0.22;
const GAS_GIANT_JET_PROFILE_SEED_SALT: u64 = 0x8f3f_73b5_cf1c_9ade;
const GAS_GIANT_MARBLED_STYLE_SEED_SALT: u64 = 0x27b4_5d91_c86a_30ef;
const GAS_GIANT_STORM_DYNAMICS_SEED_SALT: u64 = 0x6a29_3c87_f054_b1de;
const SURFACE_FEATURE_COUNT: usize = 32;
const MAX_GAS_GIANT_STORMS: usize = 8;
const MAX_GAS_GIANT_BANDS: usize = 10;
const SPHERE_LOD_BASE_SUBDIVISIONS: u32 = 2;
const SPHERE_LOD_LEVEL_COUNT: usize = 5;
const SPHERE_LOD_BASE_DIAMETER_PX: f32 = 24.0;
// Fine cloud eddies turn over much faster than their planet-scale band/storm
// structures. This is a temporary visual rate, not a bulk-wind velocity.
const GAS_FINE_CLOUD_TURNOVER_RATE: f64 = 1_000.0;
const GAS_FINE_CLOUD_ADVECTION_FACTOR: f64 = 3.0;
// Programmer-tunable temporal antialiasing strength for gas-cloud detail.
const GAS_TEMPORAL_FILTER_STRENGTH: f32 = 1.5;
const CLOUD_WIND_SPEED_MULTIPLIERS: [f64; 16] = [
    1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0, 10.0, 20.0, 50.0, 100.0, 250.0, 500.0, 1_000.0,
];

#[derive(Resource, Clone, Copy)]
pub(super) struct CloudWindSpeedMultiplier {
    index: usize,
    phase_offset_seconds: f64,
    fine_phase_offset_seconds: f64,
}

impl Default for CloudWindSpeedMultiplier {
    fn default() -> Self {
        Self {
            index: 0,
            phase_offset_seconds: 0.0,
            fine_phase_offset_seconds: 0.0,
        }
    }
}

impl CloudWindSpeedMultiplier {
    pub(super) fn multiplier(self) -> f64 {
        CLOUD_WIND_SPEED_MULTIPLIERS[self.index]
    }

    fn effective_elapsed_seconds(self, elapsed_seconds: f64) -> f64 {
        elapsed_seconds * self.multiplier() + self.phase_offset_seconds
    }

    fn fine_relative_advection_phase(
        self,
        elapsed_seconds: f64,
        wind_speed_m_s: f32,
        radius_m: f64,
        fine_turnover_multiplier: f32,
    ) -> f32 {
        if !elapsed_seconds.is_finite()
            || !wind_speed_m_s.is_finite()
            || wind_speed_m_s <= 0.0
            || !radius_m.is_finite()
            || radius_m <= 0.0
            || !fine_turnover_multiplier.is_finite()
            || fine_turnover_multiplier <= 0.0
        {
            return 0.0;
        }

        let coarse_multiplier = self.multiplier();
        // W scales both the resolved wind and the fine cloud turnover. The fine
        // phase is made relative to the coarse phase below, so their shared
        // motion is not counted twice in the shader.
        let fine_multiplier = coarse_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let relative_elapsed = elapsed_seconds
            * (fine_multiplier * f64::from(fine_turnover_multiplier) - coarse_multiplier)
            + self.fine_phase_offset_seconds * f64::from(fine_turnover_multiplier)
            - self.phase_offset_seconds;
        let angular_rate = f64::from(wind_speed_m_s) / radius_m * GAS_FINE_CLOUD_ADVECTION_FACTOR;
        let phase = relative_elapsed * angular_rate;
        if !phase.is_finite() || !angular_rate.is_finite() || angular_rate <= 0.0 {
            return 0.0;
        }
        phase.rem_euclid(TAU) as f32
    }

    fn cycle(&mut self, elapsed_seconds: f64) -> Result<f64, String> {
        let previous_multiplier = self.multiplier();
        let next_index = (self.index + 1) % CLOUD_WIND_SPEED_MULTIPLIERS.len();
        let next_multiplier = CLOUD_WIND_SPEED_MULTIPLIERS[next_index];
        let next_phase_offset =
            self.phase_offset_seconds + elapsed_seconds * (previous_multiplier - next_multiplier);
        let previous_fine_multiplier = previous_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let next_fine_multiplier = next_multiplier * GAS_FINE_CLOUD_TURNOVER_RATE;
        let next_fine_phase_offset = self.fine_phase_offset_seconds
            + elapsed_seconds * (previous_fine_multiplier - next_fine_multiplier);
        if !next_phase_offset.is_finite() || !next_fine_phase_offset.is_finite() {
            return Err("cloud wind phase offset overflowed".to_owned());
        }

        self.index = next_index;
        self.phase_offset_seconds = next_phase_offset;
        self.fine_phase_offset_seconds = next_fine_phase_offset;
        Ok(next_multiplier)
    }
}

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
        .init_resource::<CloudWindSpeedMultiplier>()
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
    mesh_lod_index: usize,
}

#[derive(Component)]
struct StarLight {
    body_id: BodyId,
}

#[derive(Clone, Resource)]
struct SharedSphereMeshes {
    levels: [Handle<Mesh>; SPHERE_LOD_LEVEL_COUNT],
}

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
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(super) appearance: SurfaceAppearance,
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(super) lighting_gain: f32,
    material: Handle<SolarMappedMaterial>,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(super) struct SurfaceAppearance {
    pub(super) version: u32,
    pub(super) seed: u64,
    pub(super) profile: &'static str,
    pub(super) base_color_srgb: [f32; 3],
    pub(super) accent_color_srgb: [f32; 3],
    pub(super) storm_color_srgb: [f32; 3],
    pub(super) storm_colors_srgb: [[f32; 3]; MAX_GAS_GIANT_STORMS],
    pub(super) storm_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(super) storm_flow_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    pub(super) has_major_storm: bool,
    pub(super) band_palette_srgb: [[f32; 3]; MAX_GAS_GIANT_BANDS],
    pub(super) band_traits: [[f32; 4]; MAX_GAS_GIANT_BANDS],
    pub(super) jet_speed_multipliers: [f32; MAX_GAS_GIANT_BANDS],
    pub(super) marbled_style: bool,
    shader_kind: f32,
    pub(super) band_strength: f32,
    pub(super) crater_strength: f32,
    pub(super) noise_strength: f32,
    pub(super) relief_strength: f32,
    pub(super) crater_count: usize,
    pub(super) storm_count: usize,
    pub(super) irradiation_factor: f32,
    pub(super) band_count: f32,
    pub(super) turbulence_strength: f32,
    pub(super) storm_strength: f32,
    pub(super) cloud_relief_strength: f32,
    pub(super) cloud_wind_speed_m_s: f32,
    pub(super) cloud_wind_shear: f32,
    pub(super) cloud_fine_turnover_multiplier: f32,
    noise_offset: Vec3,
    pub(super) features: [Vec4; SURFACE_FEATURE_COUNT],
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

#[allow(clippy::too_many_arguments)]
fn spawn_system_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    mut gizmo_assets: ResMut<Assets<GizmoAsset>>,
    body_records: Query<(Entity, &BodyRecord)>,
    frame_records: Query<(Entity, &OrbitalFrameRecord)>,
    metadata: Res<GeneratedSystemMetadata>,
    display_scale: Res<DisplayScale>,
    mut presentation: ResMut<PresentationState>,
) {
    let sphere_meshes = create_sphere_lod_meshes(&mut meshes);
    commands.insert_resource(sphere_meshes.clone());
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
        &sphere_meshes,
        bodies,
        frames,
        metadata.seed,
        *display_scale,
        metadata.resolved_config.gas_giant_appearance,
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

// Each finer sphere stores the position on its parent icosphere at every
// vertex. The vertex shader morphs from those parent positions to the refined
// sphere across a projected-size interval, so LOD changes preserve the outline.
fn create_sphere_lod_meshes(meshes: &mut Assets<Mesh>) -> SharedSphereMeshes {
    let golden_ratio = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut vertices = vec![
        Vec3::new(-1.0, golden_ratio, 0.0),
        Vec3::new(1.0, golden_ratio, 0.0),
        Vec3::new(-1.0, -golden_ratio, 0.0),
        Vec3::new(1.0, -golden_ratio, 0.0),
        Vec3::new(0.0, -1.0, golden_ratio),
        Vec3::new(0.0, 1.0, golden_ratio),
        Vec3::new(0.0, -1.0, -golden_ratio),
        Vec3::new(0.0, 1.0, -golden_ratio),
        Vec3::new(golden_ratio, 0.0, -1.0),
        Vec3::new(golden_ratio, 0.0, 1.0),
        Vec3::new(-golden_ratio, 0.0, -1.0),
        Vec3::new(-golden_ratio, 0.0, 1.0),
    ]
    .into_iter()
    .map(Vec3::normalize)
    .collect::<Vec<_>>();
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ]
    .into_iter()
    .map(|face| face.map(|index| index as u32))
    .collect::<Vec<_>>();
    orient_sphere_faces_outward(&vertices, &mut faces);

    let mut levels = Vec::with_capacity(SPHERE_LOD_LEVEL_COUNT);
    let maximum_subdivision = SPHERE_LOD_BASE_SUBDIVISIONS + SPHERE_LOD_LEVEL_COUNT as u32 - 1;
    for subdivision in 1..=maximum_subdivision {
        let mut midpoint_cache = HashMap::with_capacity(faces.len());
        let mut child_vertices = vertices.clone();
        let mut parent_a_positions = vertices.clone();
        let mut parent_b_positions = vertices.clone();
        let mut child_faces = Vec::with_capacity(faces.len() * 4);

        for [a, b, c] in faces.iter().copied() {
            let ab = sphere_midpoint(
                a,
                b,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            let bc = sphere_midpoint(
                b,
                c,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            let ca = sphere_midpoint(
                c,
                a,
                &vertices,
                &mut child_vertices,
                &mut parent_a_positions,
                &mut parent_b_positions,
                &mut midpoint_cache,
            );
            child_faces.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }

        vertices = child_vertices;
        faces = child_faces;
        if subdivision >= SPHERE_LOD_BASE_SUBDIVISIONS {
            let (parent_a, parent_b) = if subdivision == SPHERE_LOD_BASE_SUBDIVISIONS {
                (&vertices, &vertices)
            } else {
                (&parent_a_positions, &parent_b_positions)
            };
            levels.push(meshes.add(icosphere_mesh(&vertices, parent_a, parent_b, &faces)));
        }
    }

    let levels: [Handle<Mesh>; SPHERE_LOD_LEVEL_COUNT] = levels
        .try_into()
        .unwrap_or_else(|_| panic!("sphere LOD generator produced the wrong level count"));
    SharedSphereMeshes { levels }
}

fn sphere_midpoint(
    first: u32,
    second: u32,
    parent_vertices: &[Vec3],
    child_vertices: &mut Vec<Vec3>,
    parent_a_positions: &mut Vec<Vec3>,
    parent_b_positions: &mut Vec<Vec3>,
    midpoint_cache: &mut HashMap<(u32, u32), u32>,
) -> u32 {
    let edge = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    if let Some(&index) = midpoint_cache.get(&edge) {
        return index;
    }

    let first_position = parent_vertices[first as usize];
    let second_position = parent_vertices[second as usize];
    let parent_position = (first_position + second_position) * 0.5;
    let index = child_vertices.len() as u32;
    child_vertices.push(parent_position.normalize());
    parent_a_positions.push(first_position);
    parent_b_positions.push(second_position);
    midpoint_cache.insert(edge, index);
    index
}

fn orient_sphere_faces_outward(vertices: &[Vec3], faces: &mut [[u32; 3]]) {
    for [a, b, c] in faces {
        let first = vertices[*a as usize];
        let second = vertices[*b as usize];
        let third = vertices[*c as usize];
        if (second - first).cross(third - first).dot(first) < 0.0 {
            std::mem::swap(b, c);
        }
    }
}

fn icosphere_mesh(
    vertices: &[Vec3],
    parent_a_positions: &[Vec3],
    parent_b_positions: &[Vec3],
    faces: &[[u32; 3]],
) -> Mesh {
    let encoded_parent_a = parent_a_positions
        .iter()
        .map(|position| {
            [
                position.x * 0.5 + 0.5,
                position.y * 0.5 + 0.5,
                position.z * 0.5 + 0.5,
                1.0,
            ]
        })
        .collect::<Vec<_>>();
    let encoded_parent_b_uv0 = parent_b_positions
        .iter()
        .map(|position| [position.x * 0.5 + 0.5, position.y * 0.5 + 0.5])
        .collect::<Vec<_>>();
    let encoded_parent_b_uv1 = parent_b_positions
        .iter()
        .map(|position| [position.z * 0.5 + 0.5, 0.0])
        .collect::<Vec<_>>();
    let indices = faces
        .iter()
        .flat_map(|face| face.iter().copied())
        .collect::<Vec<_>>();
    let positions = vertices
        .iter()
        .map(|position| position.to_array())
        .collect::<Vec<_>>();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, encoded_parent_a);
    // UVs are unused by this procedural material and stay available in every
    // Bevy prepass variant; together they carry the second geomorph endpoint.
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, encoded_parent_b_uv0);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, encoded_parent_b_uv1);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[allow(clippy::too_many_arguments)]
fn populate_presentation(
    commands: &mut Commands,
    sphere_meshes: &SharedSphereMeshes,
    mut bodies: Vec<(Entity, BodyRecord)>,
    mut frames: Vec<(Entity, OrbitalFrameRecord)>,
    system_seed: u64,
    display_scale: DisplayScale,
    gas_giant_appearance: GasGiantAppearanceSettings,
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

    let stellar_luminosity_w = bodies
        .iter()
        .filter(|(_, record)| record.kind == BodyKind::Star)
        .map(|(_, record)| record.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W))
        .sum();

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
        let appearance = surface_appearance(
            system_seed,
            &record,
            stellar_luminosity_w,
            gas_giant_appearance,
        );
        let material = materials.add(SolarMappedMaterial {
            base: body_material_for_kind(record.kind, appearance),
            extension: SolarMappedLighting {
                params: SolarMappedUniform::from_appearance(appearance),
            },
        });
        let proxy_entity = commands
            .spawn((
                Name::new(format!("visual proxy for {}", record.id)),
                RenderProxy {
                    body_id: record.id,
                    mesh_lod_index: 0,
                },
                Mesh3d(sphere_meshes.levels[0].clone()),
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
            appearance,
            lighting_gain: 1.0,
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

    if keyboard.just_pressed(KeyCode::KeyT) {
        actions.push_local(GameAction::CycleSimulationSpeed);
    }

    if keyboard.just_pressed(KeyCode::KeyW) {
        actions.push_local(GameAction::CycleCloudWindSpeedMultiplier);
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
    cloud_wind_speed_multiplier: ResMut<'w, CloudWindSpeedMultiplier>,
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
        mut cloud_wind_speed_multiplier,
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
                &mut cloud_wind_speed_multiplier,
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
    sphere_meshes: Res<SharedSphereMeshes>,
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
        &sphere_meshes,
        bodies,
        frames,
        metadata.seed,
        *display_scale,
        metadata.resolved_config.gas_giant_appearance,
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
    cloud_wind_speed_multiplier: &mut CloudWindSpeedMultiplier,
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
        GameAction::CycleSimulationSpeed => {
            let (label, time_scale, paused) = if clock.is_paused() || clock.time_scale() == 0.0 {
                ("real time", 1.0, false)
            } else if clock.time_scale() == 1.0 {
                ("1/32 default", DEFAULT_SANDBOX_TIME_SCALE / 32.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 32.0 {
                ("1/16 default", DEFAULT_SANDBOX_TIME_SCALE / 16.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 16.0 {
                ("1/8 default", DEFAULT_SANDBOX_TIME_SCALE / 8.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 8.0 {
                ("1/4 default", DEFAULT_SANDBOX_TIME_SCALE / 4.0, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE / 4.0 {
                ("half default", DEFAULT_SANDBOX_TIME_SCALE * 0.5, false)
            } else if clock.time_scale() == DEFAULT_SANDBOX_TIME_SCALE * 0.5 {
                ("default", DEFAULT_SANDBOX_TIME_SCALE, false)
            } else {
                ("stopped", clock.time_scale(), true)
            };
            clock
                .set_time_scale(time_scale)
                .map_err(|error| error.to_string())?;
            clock.set_paused(paused);
            info!("simulation speed: {label}");
        }
        GameAction::CycleCloudWindSpeedMultiplier => {
            let multiplier = cloud_wind_speed_multiplier.cycle(clock.elapsed_seconds())?;
            info!("gas giant cloud wind speed multiplier: {multiplier}x");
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
    time: Res<Time<Real>>,
    clock: Res<SandboxClock>,
    cloud_wind_speed_multiplier: Res<CloudWindSpeedMultiplier>,
    display_scale: Res<DisplayScale>,
    navigation: Res<NavigationState>,
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    sphere_meshes: Res<SharedSphereMeshes>,
    mut presentation: ResMut<PresentationState>,
    mut materials: ResMut<Assets<SolarMappedMaterial>>,
    body_records: Query<&BodyRecord>,
    frame_records: Query<&OrbitalFrameRecord>,
    mut render_proxies: Query<
        (&mut RenderProxy, &mut Transform, &mut Mesh3d),
        (Without<Gizmo>, Without<StarLight>),
    >,
    mut star_lights: Query<(&StarLight, &mut Transform, &mut PointLight)>,
    mut gizmos: Gizmos,
) {
    let (camera, _, projection) = *camera;
    let viewport_height = camera
        .physical_viewport_size()
        .map_or_else(
            || UVec2::new(window.physical_width(), window.physical_height()),
            |size| size,
        )
        .y as f32;
    let vertical_fov_rad = vertical_fov(projection);
    let cloud_elapsed_seconds =
        cloud_wind_speed_multiplier.effective_elapsed_seconds(clock.elapsed_seconds());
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
    let simulated_frame_delta_seconds = if clock.is_paused() {
        0.0
    } else {
        (clock.time_scale() * time.delta_secs_f64()).max(0.0)
    };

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

        let lighting_gain = presentation_illumination_gain(
            body_link.kind,
            physical_position_m,
            display_position,
            body_orbit_blend,
            &presentation,
            &body_records,
        );
        presentation.bodies[index].lighting_gain = lighting_gain;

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
        let orientation = body
            .spin
            .orientation_at_seconds(clock.elapsed_seconds())
            .unwrap_or(bevy::math::DQuat::IDENTITY);
        let camera_depth = (display_position - camera_position).dot(view_direction);
        let projected_diameter_px = if camera_depth > 0.0 && viewport_height > 0.0 {
            (2.0 * (display_radius / camera_depth).atan() / vertical_fov_rad * viewport_height)
                .max(0.0)
        } else {
            0.0
        };
        let (mesh_lod_index, mesh_morph) = sphere_lod_for_projected_diameter(projected_diameter_px);
        let close_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_diameter_px - 180.0) / (520.0 - 180.0))
        } else {
            0.0
        };
        let ultra_close_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_diameter_px - 900.0) / (2_200.0 - 900.0))
        } else {
            0.0
        };
        let projected_view_fraction = projected_diameter_px / viewport_height.max(1.0);
        let relief_detail = if body_link.kind == BodyKind::GasGiant {
            smoothstep01((projected_view_fraction - 1.2) / (1.8 - 1.2))
        } else {
            0.0
        };
        let wind_phase = cloud_wind_phase(
            cloud_elapsed_seconds,
            body_link.appearance.cloud_wind_speed_m_s,
            body.radius_m,
        );
        // Preserve a continuous relative phase for fine cloud advection. Compute
        // the difference before wrapping so separate phase wraps cannot snap the
        // high-frequency texture or make it appear to reflect.
        let fine_cloud_phase = cloud_wind_speed_multiplier.fine_relative_advection_phase(
            clock.elapsed_seconds(),
            body_link.appearance.cloud_wind_speed_m_s,
            body.radius_m,
            body_link.appearance.cloud_fine_turnover_multiplier,
        );
        let wind_rate =
            f64::from(body_link.appearance.cloud_wind_speed_m_s) / body.radius_m.max(1.0);
        let wind_multiplier = cloud_wind_speed_multiplier.multiplier();
        let coarse_cloud_step = wind_rate * wind_multiplier * simulated_frame_delta_seconds;
        let fine_cloud_step = wind_rate
            * GAS_FINE_CLOUD_ADVECTION_FACTOR
            * (wind_multiplier
                * GAS_FINE_CLOUD_TURNOVER_RATE
                * f64::from(body_link.appearance.cloud_fine_turnover_multiplier)
                - wind_multiplier)
            * simulated_frame_delta_seconds;
        let gas_motion = Vec4::new(
            coarse_cloud_step.clamp(0.0, 1.0e12) as f32,
            fine_cloud_step.abs().clamp(0.0, 1.0e12) as f32,
            GAS_TEMPORAL_FILTER_STRENGTH,
            0.0,
        );
        let gas_flow = Vec4::new(
            wind_phase,
            body_link.appearance.cloud_wind_shear,
            body_link.appearance.cloud_wind_speed_m_s,
            fine_cloud_phase,
        );
        let lod = Vec4::new(mesh_morph, close_detail, relief_detail, ultra_close_detail);
        if materials.get(&body_link.material).is_some_and(|material| {
            let params = &material.extension.params;
            params.position_transform != position_transform
                || params.illumination.x != lighting_gain
                || params.gas_flow != gas_flow
                || params.gas_motion != gas_motion
                || params.lod != lod
        }) {
            if let Some(mut material) = materials.get_mut(&body_link.material) {
                let params = &mut material.extension.params;
                params.position_transform = position_transform;
                params.illumination.x = lighting_gain;
                params.gas_flow = gas_flow;
                params.gas_motion = gas_motion;
                params.lod = lod;
            }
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

        if let Ok((mut proxy, mut transform, mut mesh)) =
            render_proxies.get_mut(body_link.proxy_entity)
        {
            debug_assert_eq!(proxy.body_id, body_link.body_id);
            if proxy.mesh_lod_index != mesh_lod_index {
                mesh.0 = sphere_meshes.levels[mesh_lod_index].clone();
                proxy.mesh_lod_index = mesh_lod_index;
            }
            transform.translation = display_position;
            transform.scale = Vec3::splat(display_radius);
            transform.rotation = Quat::from_xyzw(
                orientation.x as f32,
                orientation.y as f32,
                orientation.z as f32,
                orientation.w as f32,
            );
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
            let projected_orbit_radius_px = projected_orbit_radius_px(
                local_orbit_bound,
                parent_position,
                camera_position,
                viewport_height,
                vertical_fov_rad,
            );
            let segment_count =
                orbit_line_segment_count(projected_orbit_radius_px, orbit.eccentricity);
            gizmos.linestrip(
                orbit_path_points(
                    orbit,
                    *display_scale,
                    mapping_kind,
                    parent_presentation_radius,
                    presentation_radius,
                    body_orbit_blend,
                    segment_count,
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

fn sphere_lod_for_projected_diameter(projected_diameter_px: f32) -> (usize, f32) {
    if !projected_diameter_px.is_finite() || projected_diameter_px < SPHERE_LOD_BASE_DIAMETER_PX {
        return (0, 0.0);
    }

    let mut lower_bound = SPHERE_LOD_BASE_DIAMETER_PX;
    for mesh_lod_index in 1..SPHERE_LOD_LEVEL_COUNT {
        let upper_bound = lower_bound * 2.0;
        if projected_diameter_px < upper_bound {
            let amount = (projected_diameter_px - lower_bound) / (upper_bound - lower_bound);
            return (mesh_lod_index, smoothstep01(amount));
        }
        lower_bound = upper_bound;
    }

    (SPHERE_LOD_LEVEL_COUNT - 1, 1.0)
}

fn smoothstep01(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn cloud_wind_phase(elapsed_seconds: f64, wind_speed_m_s: f32, radius_m: f64) -> f32 {
    if !elapsed_seconds.is_finite()
        || !wind_speed_m_s.is_finite()
        || wind_speed_m_s <= 0.0
        || !radius_m.is_finite()
        || radius_m <= 0.0
    {
        return 0.0;
    }

    let angular_rate = f64::from(wind_speed_m_s) / radius_m;
    let period_seconds = TAU / angular_rate;
    if !period_seconds.is_finite() || period_seconds <= 0.0 {
        return 0.0;
    }
    (elapsed_seconds.rem_euclid(period_seconds) * angular_rate).rem_euclid(TAU) as f32
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct SolarMappedLighting {
    #[uniform(100)]
    params: SolarMappedUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Default)]
struct SolarMappedUniform {
    position_transform: Vec4,
    surface: Vec4,
    noise_offset: Vec4,
    illumination: Vec4,
    accent_color: Vec4,
    storm_colors: [Vec4; MAX_GAS_GIANT_STORMS],
    storm_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    storm_flow_profiles: [Vec4; MAX_GAS_GIANT_STORMS],
    band_palette: [Vec4; MAX_GAS_GIANT_BANDS],
    band_traits: [Vec4; MAX_GAS_GIANT_BANDS],
    jet_speed_profiles: [Vec4; MAX_GAS_GIANT_BANDS],
    relief: Vec4,
    gas: Vec4,
    gas_style: Vec4,
    gas_flow: Vec4,
    gas_motion: Vec4,
    lod: Vec4,
    features: [Vec4; SURFACE_FEATURE_COUNT],
}

impl SolarMappedUniform {
    fn from_appearance(appearance: SurfaceAppearance) -> Self {
        let accent = Color::srgb(
            appearance.accent_color_srgb[0],
            appearance.accent_color_srgb[1],
            appearance.accent_color_srgb[2],
        )
        .to_linear();
        let storm_colors = std::array::from_fn(|index| {
            let storm = Color::srgb(
                appearance.storm_colors_srgb[index][0],
                appearance.storm_colors_srgb[index][1],
                appearance.storm_colors_srgb[index][2],
            )
            .to_linear();
            let major_storm = appearance.has_major_storm && index == 0;
            Vec4::new(
                storm.red,
                storm.green,
                storm.blue,
                if major_storm { 1.0 } else { 0.0 },
            )
        });
        let band_palette = std::array::from_fn(|index| {
            let band = Color::srgb(
                appearance.band_palette_srgb[index][0],
                appearance.band_palette_srgb[index][1],
                appearance.band_palette_srgb[index][2],
            )
            .to_linear();
            Vec4::new(band.red, band.green, band.blue, 1.0)
        });
        let band_traits =
            std::array::from_fn(|index| Vec4::from_array(appearance.band_traits[index]));
        let jet_speed_profiles = std::array::from_fn(|index| {
            Vec4::new(appearance.jet_speed_multipliers[index], 0.0, 0.0, 0.0)
        });
        Self {
            position_transform: Vec4::new(1.0, 0.0, 0.0, 0.0),
            surface: Vec4::new(
                appearance.shader_kind,
                appearance.band_strength,
                appearance.crater_strength,
                appearance.noise_strength,
            ),
            noise_offset: appearance
                .noise_offset
                .extend(appearance.storm_count as f32),
            illumination: Vec4::X,
            accent_color: Vec4::new(accent.red, accent.green, accent.blue, 1.0),
            storm_colors,
            storm_profiles: appearance.storm_profiles,
            storm_flow_profiles: appearance.storm_flow_profiles,
            band_palette,
            band_traits,
            jet_speed_profiles,
            relief: Vec4::new(appearance.relief_strength, 0.008, 0.0025, 0.14),
            gas: Vec4::new(
                appearance.band_count,
                appearance.turbulence_strength,
                appearance.cloud_relief_strength,
                appearance.storm_strength,
            ),
            gas_style: Vec4::new(
                if appearance.marbled_style { 1.0 } else { 0.0 },
                0.0,
                0.0,
                0.0,
            ),
            gas_flow: Vec4::new(
                0.0,
                appearance.cloud_wind_shear,
                appearance.cloud_wind_speed_m_s,
                0.0,
            ),
            gas_motion: Vec4::new(0.0, 0.0, GAS_TEMPORAL_FILTER_STRENGTH, 0.0),
            lod: Vec4::ZERO,
            features: appearance.features,
        }
    }
}

impl MaterialExtension for SolarMappedLighting {
    fn vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        SOLAR_MAPPED_SHADER_PATH.into()
    }
}

fn body_material_for_kind(kind: BodyKind, appearance: SurfaceAppearance) -> StandardMaterial {
    let mut material = match kind {
        BodyKind::Star => StandardMaterial {
            base_color: Color::srgb(1.0, 0.65, 0.24),
            emissive: LinearRgba::rgb(4.0, 1.7, 0.45),
            ..default()
        },
        _ => StandardMaterial::from(Color::srgb(
            appearance.base_color_srgb[0],
            appearance.base_color_srgb[1],
            appearance.base_color_srgb[2],
        )),
    };
    if kind != BodyKind::Star {
        material.perceptual_roughness = match kind {
            BodyKind::GasGiant => 0.72,
            BodyKind::IcyMoon => 0.84,
            BodyKind::RockyPlanet | BodyKind::RockyMoon => 0.92,
            BodyKind::Star => unreachable!(),
        };
    }
    // The lighting extension operates on physicalized positions in its forward fragment shader.
    material.opaque_render_method = OpaqueRendererMethod::Forward;
    material
}

const MAX_PRESENTATION_ILLUMINATION_GAIN: f64 = 64.0;

fn presentation_illumination_gain(
    body_kind: BodyKind,
    physical_position_m: DVec3,
    display_position: Vec3,
    physical_orbit_blend: f32,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    if body_kind == BodyKind::Star {
        return 1.0;
    }

    let mut physical_irradiance = 0.0_f64;
    let mut display_irradiance = 0.0_f64;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if star_link.kind != BodyKind::Star {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(star_physical_position) = presentation.physical_positions_m.get(star_index) else {
            continue;
        };
        let Some(star_display_position) = presentation.display_positions.get(star_index) else {
            continue;
        };
        let luminosity_w = star.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W);
        let physical_distance_m = physical_position_m
            .distance(*star_physical_position)
            .max(1.0);
        let display_distance_m = f64::from(display_position.distance(*star_display_position))
            * DisplayScale::METERS_PER_DISPLAY_UNIT;
        let display_distance_m = display_distance_m.clamp(1.0, ASTRONOMICAL_UNIT_M);
        physical_irradiance += luminosity_w / physical_distance_m.powi(2);
        display_irradiance += luminosity_w / display_distance_m.powi(2);
    }

    if !physical_irradiance.is_finite()
        || physical_irradiance <= 0.0
        || !display_irradiance.is_finite()
    {
        return 1.0;
    }

    let requested_gain = (display_irradiance / physical_irradiance).max(1.0);
    let correction = (requested_gain.min(MAX_PRESENTATION_ILLUMINATION_GAIN) - 1.0)
        .mul_add(f64::from(1.0 - physical_orbit_blend.clamp(0.0, 1.0)), 1.0);
    correction as f32
}

#[derive(Clone, Copy)]
struct AppearancePalette {
    profile: &'static str,
    base: [f32; 3],
    accent: [f32; 3],
    bands: f32,
    craters: f32,
    noise: f32,
}

#[derive(Clone, Copy)]
struct GasGiantTraits {
    storm_color_srgb: [f32; 3],
    storm_colors_srgb: [[f32; 3]; MAX_GAS_GIANT_STORMS],
    has_major_storm: bool,
    band_palette_srgb: [[f32; 3]; MAX_GAS_GIANT_BANDS],
    band_traits: [[f32; 4]; MAX_GAS_GIANT_BANDS],
    jet_speed_multipliers: [f32; MAX_GAS_GIANT_BANDS],
    band_count: f32,
    turbulence_strength: f32,
    storm_strength: f32,
    cloud_relief_strength: f32,
    cloud_wind_speed_m_s: f32,
    cloud_wind_shear: f32,
    cloud_fine_turnover_multiplier: f32,
    storm_count: usize,
    irradiation_factor: f32,
}

fn mean_gas_giant_log10_irradiation_flux(
    body: &BodyRecord,
    stellar_luminosity_w: f64,
) -> Option<f64> {
    let Some(orbit) = body.orbit else {
        return None;
    };
    if stellar_luminosity_w <= 0.0 || !stellar_luminosity_w.is_finite() {
        return None;
    }

    let semi_major_axis_au = orbit.semi_major_axis_m / ASTRONOMICAL_UNIT_M;
    if semi_major_axis_au <= 0.0 || !semi_major_axis_au.is_finite() {
        return None;
    }

    // Time-averaged inverse-square flux for a Kepler ellipse. The luminosity sum
    // is a low-cost tendency for multi-star systems, not a climate solution.
    Some(
        (stellar_luminosity_w / SOLAR_LUMINOSITY_W).log10()
            - 2.0 * semi_major_axis_au.log10()
            - 0.5 * (1.0 - orbit.eccentricity * orbit.eccentricity).log10(),
    )
}

fn mean_gas_giant_irradiation_factor(body: &BodyRecord, stellar_luminosity_w: f64) -> f32 {
    let Some(log10_flux) = mean_gas_giant_log10_irradiation_flux(body, stellar_luminosity_w) else {
        return 0.0;
    };
    ((log10_flux + 3.0) / 2.5).clamp(0.0, 1.0) as f32
}

fn generate_gas_giant_cloud_wind(
    random: &mut AppearanceRandom,
    body: &BodyRecord,
    stellar_luminosity_w: f64,
) -> (f32, f32) {
    let log10_flux = mean_gas_giant_log10_irradiation_flux(body, stellar_luminosity_w)
        .unwrap_or(-6.0)
        .clamp(-12.0, 12.0);
    let stellar_flux = 10.0_f64.powf(log10_flux);
    let equilibrium_temperature_k = 278.3 * stellar_flux.powf(0.25);
    let irradiation_wind_m_s = 350.0 * (equilibrium_temperature_k / 278.3 - 1.0).max(0.0).sqrt();
    let intrinsic_wind_m_s = random.range_f32(150.0, 500.0);
    let rotation_rate = body.spin.angular_speed_rad_s.abs();
    let reference_rotation_rate = TAU / (9.925 * 3_600.0);
    let rotation_factor = (rotation_rate / reference_rotation_rate)
        .clamp(0.4, 4.0)
        .sqrt()
        .clamp(0.65, 1.6);
    let wind_speed_m_s = ((f64::from(intrinsic_wind_m_s).powi(2) + irradiation_wind_m_s.powi(2))
        .sqrt()
        * f64::from(rotation_factor)
        * f64::from(random.range_f32(0.85, 1.15)))
    .clamp(80.0, 3_500.0) as f32;
    let differential_shear = random.range_f32(0.08, 0.24);
    (wind_speed_m_s, differential_shear)
}

fn generate_gas_giant_jet_speed_multipliers(
    random: &mut AppearanceRandom,
) -> [f32; MAX_GAS_GIANT_BANDS] {
    std::array::from_fn(|_| {
        let retrograde = random.range_f32(0.0, 1.0) < GAS_GIANT_RETROGRADE_JET_PROBABILITY;
        let magnitude = if retrograde {
            random.range_f32(0.65, 1.05)
        } else {
            random.range_f32(0.85, 1.20)
        };
        if retrograde { -magnitude } else { magnitude }
    })
}

fn interpolate_color(first: [f32; 3], second: [f32; 3], amount: f32) -> [f32; 3] {
    std::array::from_fn(|index| first[index] + (second[index] - first[index]) * amount)
}

fn gas_color_ramp(
    cold: [f32; 3],
    saturn_like: [f32; 3],
    jovian_like: [f32; 3],
    irradiation_factor: f32,
) -> [f32; 3] {
    if irradiation_factor < 0.35 {
        interpolate_color(cold, saturn_like, irradiation_factor / 0.35)
    } else {
        interpolate_color(saturn_like, jovian_like, (irradiation_factor - 0.35) / 0.65)
    }
}

fn srgb_to_hsv(color: [f32; 3]) -> [f32; 3] {
    let maximum = color[0].max(color[1]).max(color[2]);
    let minimum = color[0].min(color[1]).min(color[2]);
    let chroma = maximum - minimum;
    let hue = if chroma <= f32::EPSILON {
        0.0
    } else if maximum == color[0] {
        ((color[1] - color[2]) / chroma).rem_euclid(6.0) / 6.0
    } else if maximum == color[1] {
        ((color[2] - color[0]) / chroma + 2.0) / 6.0
    } else {
        ((color[0] - color[1]) / chroma + 4.0) / 6.0
    };
    let saturation = if maximum <= f32::EPSILON {
        0.0
    } else {
        chroma / maximum
    };
    [hue.rem_euclid(1.0), saturation, maximum]
}

fn hsv_to_srgb(hue: f32, saturation: f32, value: f32) -> [f32; 3] {
    let hue_sector = hue.rem_euclid(1.0) * 6.0;
    let chroma = value * saturation;
    let secondary = chroma * (1.0 - (hue_sector.rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = if hue_sector < 1.0 {
        (chroma, secondary, 0.0)
    } else if hue_sector < 2.0 {
        (secondary, chroma, 0.0)
    } else if hue_sector < 3.0 {
        (0.0, chroma, secondary)
    } else if hue_sector < 4.0 {
        (0.0, secondary, chroma)
    } else if hue_sector < 5.0 {
        (secondary, 0.0, chroma)
    } else {
        (chroma, 0.0, secondary)
    };
    let offset = value - chroma;
    [red + offset, green + offset, blue + offset]
}

fn vary_gas_palette_color(
    color: [f32; 3],
    hue_offset: f32,
    saturation_scale: f32,
    value_scale: f32,
) -> [f32; 3] {
    let [hue, saturation, value] = srgb_to_hsv(color);
    hsv_to_srgb(
        hue + hue_offset,
        (saturation * saturation_scale).clamp(0.0, 1.0),
        (value * value_scale).clamp(0.0, 1.0),
    )
}

fn derive_gas_storm_color(base_color: [f32; 3], band_color: [f32; 3], whimsy: f32) -> [f32; 3] {
    let family_color = interpolate_color(base_color, band_color, 0.5);
    let [family_hue, family_saturation, family_value] = srgb_to_hsv(family_color);

    if family_saturation < 0.14 {
        let saturation = whimsy * 0.28;
        return hsv_to_srgb(family_hue + whimsy * 0.18, saturation, family_value * 0.54);
    }

    let warm_family = family_hue <= 0.16 || family_hue >= 0.94;
    let cool_family = (0.48..=0.76).contains(&family_hue);
    let target_hue = if warm_family {
        0.025
    } else if cool_family {
        family_hue + if family_hue < 0.62 { 0.025 } else { -0.012 }
    } else {
        family_hue
    };
    let hue_delta = (target_hue - family_hue + 0.5).rem_euclid(1.0) - 0.5;
    let family_pull = if warm_family { 0.56 } else { 0.28 };
    let hue = family_hue + hue_delta * family_pull;
    let saturation = (family_saturation * 1.08 + 0.06).clamp(0.18, 0.94);
    let value_scale = if cool_family {
        0.60
    } else if warm_family {
        0.72
    } else {
        0.66
    };
    hsv_to_srgb(
        hue,
        saturation,
        (family_value * value_scale).clamp(0.0, 1.0),
    )
}

fn gas_white_cloud_bias(base_color: [f32; 3], band_color: [f32; 3]) -> f32 {
    let family_color = interpolate_color(base_color, band_color, 0.5);
    let [family_hue, family_saturation, _] = srgb_to_hsv(family_color);
    if family_saturation < 0.14 {
        0.34
    } else if (0.48..=0.76).contains(&family_hue) {
        0.28
    } else {
        0.0
    }
}

fn whimsical_gas_palette(random: &mut AppearanceRandom) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let base_hue = random.range_f32(0.0, 1.0);
    let band_hue = base_hue + random.range_f32(-0.24, 0.24);
    let storm_hue = base_hue + random.range_f32(-0.5, 0.5);
    (
        hsv_to_srgb(
            base_hue,
            random.range_f32(0.28, 0.94),
            random.range_f32(0.42, 0.90),
        ),
        hsv_to_srgb(
            band_hue,
            random.range_f32(0.32, 1.0),
            random.range_f32(0.48, 1.0),
        ),
        hsv_to_srgb(
            storm_hue,
            random.range_f32(0.38, 1.0),
            random.range_f32(0.56, 1.0),
        ),
    )
}

fn generate_gas_giant_palette(
    random: &mut AppearanceRandom,
    irradiation_factor: f32,
    settings: GasGiantAppearanceSettings,
    ensure_major_storm: bool,
) -> (AppearancePalette, GasGiantTraits) {
    // Irradiation biases color, but atmosphere chemistry and cloud composition
    // can move an individual world's palette away from the typical ramp.
    let broad_realistic_variation = random.range_f32(0.0, 1.0) < 0.12;
    let irradiation_bias_range = if broad_realistic_variation {
        0.38
    } else {
        0.12
    };
    let palette_irradiation_factor = (irradiation_factor
        + random.range_f32(-irradiation_bias_range, irradiation_bias_range))
    .clamp(0.0, 1.0);
    let mut base = gas_color_ramp(
        [0.20, 0.34, 0.62],
        [0.67, 0.62, 0.52],
        [0.73, 0.61, 0.47],
        palette_irradiation_factor,
    );
    let mut band = gas_color_ramp(
        [0.29, 0.43, 0.73],
        [0.78, 0.71, 0.59],
        [0.83, 0.53, 0.34],
        palette_irradiation_factor,
    );
    let mut storm = gas_color_ramp(
        [0.53, 0.71, 0.94],
        [0.88, 0.68, 0.45],
        [0.98, 0.32, 0.14],
        palette_irradiation_factor,
    );

    let (typical_hue_range, broad_hue_range) = if irradiation_factor < 0.25 {
        ((-0.08, 0.025), (-0.11, 0.025))
    } else if irradiation_factor > 0.65 {
        ((-0.075, 0.075), (-0.15, 0.15))
    } else {
        ((-0.08, 0.08), (-0.18, 0.18))
    };
    let hue_range = if broad_realistic_variation {
        broad_hue_range
    } else {
        typical_hue_range
    };
    let palette_hue_detail_range = if irradiation_factor < 0.25 {
        0.018
    } else {
        0.04
    };
    let saturation_range = if broad_realistic_variation {
        (0.45, 1.55)
    } else {
        (0.68, 1.35)
    };
    let value_range = if broad_realistic_variation {
        (0.68, 1.20)
    } else {
        (0.82, 1.16)
    };
    let shared_hue_offset = random.range_f32(hue_range.0, hue_range.1);
    let shared_saturation_scale = random.range_f32(saturation_range.0, saturation_range.1);
    let shared_value_scale = random.range_f32(value_range.0, value_range.1);
    base = vary_gas_palette_color(
        base,
        shared_hue_offset,
        shared_saturation_scale,
        shared_value_scale,
    );
    band = vary_gas_palette_color(
        band,
        shared_hue_offset + random.range_f32(-palette_hue_detail_range, palette_hue_detail_range),
        shared_saturation_scale * random.range_f32(0.92, 1.16),
        shared_value_scale * random.range_f32(0.92, 1.14),
    );
    storm = vary_gas_palette_color(
        storm,
        shared_hue_offset
            + random.range_f32(
                -palette_hue_detail_range * 1.5,
                palette_hue_detail_range * 1.5,
            ),
        shared_saturation_scale * random.range_f32(0.92, 1.32),
        shared_value_scale * random.range_f32(0.96, 1.20),
    );

    let whimsical_palette = whimsical_gas_palette(random);
    let whimsy = settings.whimsy as f32;
    base = interpolate_color(base, whimsical_palette.0, whimsy);
    band = interpolate_color(band, whimsical_palette.1, whimsy);
    storm = interpolate_color(storm, whimsical_palette.2, whimsy);

    let base = settings.base_color_srgb.unwrap_or(base);
    let band = settings.band_color_srgb.unwrap_or(band);
    let storm_color_is_overridden = settings.storm_color_srgb.is_some();
    let mut storm = settings.storm_color_srgb.unwrap_or(storm);
    if !storm_color_is_overridden {
        // Keep generated storms inside the planet's color family. Low-chroma
        // palettes stay nearly neutral; whimsy progressively widens both hue
        // and saturation instead of forcing every storm toward red.
        let family_color = interpolate_color(base, band, 0.5);
        let [family_hue, family_saturation, family_value] = srgb_to_hsv(family_color);
        let [storm_hue, storm_saturation, storm_value] = srgb_to_hsv(storm);
        let hue_delta = (storm_hue - family_hue + 0.5).rem_euclid(1.0) - 0.5;
        let hue_limit = 0.035 + whimsy * 0.465;
        let saturation_headroom = if family_saturation < 0.12 {
            // HSV hue is arbitrary near gray. Keep low-whimsy storms neutral
            // instead of allowing that unstable hue to produce a pink cast.
            0.025 + whimsy * 0.84
        } else {
            0.16 + whimsy * 0.84
        };
        let saturation_limit = (family_saturation + saturation_headroom).clamp(0.0, 1.0);
        let value = if family_saturation < 0.12 {
            family_value * random.range_f32(0.68, 0.86)
        } else {
            storm_value
        };
        storm = hsv_to_srgb(
            family_hue + hue_delta.clamp(-hue_limit, hue_limit),
            storm_saturation.min(saturation_limit),
            value.clamp(0.0, 1.0),
        );
    }
    // Preserve the former storm-ramp random draws above so band, wind and
    // palette traits remain stable; generated storm colors now start from the
    // planet's own base/band family instead of the irradiation-red ramp.
    let _legacy_storm_color = storm;
    let storm = if storm_color_is_overridden {
        settings.storm_color_srgb.unwrap_or(storm)
    } else {
        let family_storm = derive_gas_storm_color(base, band, whimsy);
        interpolate_color(family_storm, whimsical_palette.2, whimsy * 0.55)
    };
    let sampled_major_storm = random.range_f32(0.0, 1.0) < GAS_GIANT_MAJOR_STORM_PROBABILITY;
    let has_major_storm = sampled_major_storm || ensure_major_storm;
    // Fine-scale cloud turnover is a generated presentation trait layered over
    // the physical wind/radius rate; it does not change cloud_wind_speed_m_s.
    let cloud_fine_turnover_multiplier = random.range_f32(0.90, 1.45);
    let storm_colors_srgb = std::array::from_fn(|storm_index| {
        let major_storm = has_major_storm && storm_index == 0;
        let hue_range = if major_storm {
            0.018 + whimsy * 0.05
        } else {
            0.045 + whimsy * 0.12
        };
        let hue_offset = random.range_f32(-hue_range, hue_range);
        let saturation_scale = if major_storm {
            random.range_f32(0.88, 1.12)
        } else {
            random.range_f32(0.84, 1.26)
        };
        let value_scale = if major_storm {
            random.range_f32(0.90, 1.06)
        } else {
            random.range_f32(0.86, 1.13)
        };
        let storm_variant =
            vary_gas_palette_color(storm, hue_offset, saturation_scale, value_scale);
        let band_blend = if storm_color_is_overridden {
            random.range_f32(0.04, 0.20)
        } else if major_storm {
            random.range_f32(0.14, 0.28)
        } else {
            random.range_f32(0.08, 0.28)
        };
        interpolate_color(storm_variant, band, band_blend)
    });
    let band_palette_srgb = std::array::from_fn(|band_index| {
        // Even phase lanes are bright zones; odd lanes are darker belts. Each
        // remains within the generated base/band palette, with modest variation.
        let is_bright_zone = band_index % 2 == 0;
        let palette_blend = if is_bright_zone {
            random.range_f32(0.38, 0.76)
        } else {
            random.range_f32(0.04, 0.30)
        };
        let brightness = if is_bright_zone {
            random.range_f32(0.96, 1.05)
        } else {
            random.range_f32(0.92, 1.02)
        };
        let color = interpolate_color(base, band, palette_blend);
        std::array::from_fn(|channel| (color[channel] * brightness).clamp(0.0, 1.0))
    });
    let band_traits = std::array::from_fn(|_| {
        [
            random.range_f32(-0.12, 0.12),
            random.range_f32(0.72, 1.34),
            random.range_f32(0.68, 1.38),
            random.range_f32(0.94, 1.06),
        ]
    });
    let band_strength =
        (0.10 + irradiation_factor * 0.38 + random.range_f32(-0.025, 0.035)).clamp(0.07, 0.52);
    let turbulence_strength =
        (0.27 + irradiation_factor * 0.58 + random.range_f32(-0.10, 0.10)).clamp(0.18, 0.98);
    let storm_strength =
        (0.32 + irradiation_factor * 0.54 + random.range_f32(-0.10, 0.10)).clamp(0.20, 1.0);
    let cloud_relief_strength = 0.003 + irradiation_factor * 0.0035 + random.range_f32(0.0, 0.0015);
    let storm_count =
        (1 + (irradiation_factor * 2.0).round() as usize + (random.next_u64() % 2) as usize)
            .min(MAX_GAS_GIANT_STORMS);

    (
        AppearancePalette {
            profile: "irradiation-shaped-clouds",
            base,
            accent: band,
            bands: band_strength,
            craters: 0.0,
            noise: 0.12 + irradiation_factor * 0.18,
        },
        GasGiantTraits {
            storm_color_srgb: storm,
            storm_colors_srgb,
            has_major_storm,
            band_palette_srgb,
            band_traits,
            jet_speed_multipliers: [1.0; MAX_GAS_GIANT_BANDS],
            band_count: 7.0 + irradiation_factor * 1.5 + random.range_f32(-0.5, 0.5),
            turbulence_strength,
            storm_strength,
            cloud_relief_strength,
            cloud_wind_speed_m_s: 0.0,
            cloud_wind_shear: 0.0,
            cloud_fine_turnover_multiplier,
            storm_count,
            irradiation_factor,
        },
    )
}

fn surface_appearance(
    system_seed: u64,
    body: &BodyRecord,
    stellar_luminosity_w: f64,
    gas_settings: GasGiantAppearanceSettings,
) -> SurfaceAppearance {
    let version = match body.kind {
        BodyKind::GasGiant => GAS_GIANT_APPEARANCE_VERSION,
        _ => SURFACE_APPEARANCE_VERSION,
    };
    let seed = surface_seed(system_seed, body.id, version);
    let generation_seed = if body.kind == BodyKind::GasGiant {
        surface_seed(system_seed, body.id, GAS_GIANT_BASE_APPEARANCE_VERSION)
    } else {
        seed
    };
    let storm_dynamics_seed = if body.kind == BodyKind::GasGiant {
        surface_seed(
            system_seed,
            body.id,
            GAS_GIANT_STORM_DYNAMICS_APPEARANCE_VERSION,
        )
    } else {
        seed
    };
    let mut random = AppearanceRandom(generation_seed);
    let mut storm_dynamics_random = AppearanceRandom(mix_seed(
        storm_dynamics_seed ^ GAS_GIANT_STORM_DYNAMICS_SEED_SALT,
    ));
    let mut gas_traits = None;
    let mut marbled_style = false;
    let (profile, shader_kind, palette) = match body.kind {
        BodyKind::Star => (
            "stellar-emissive",
            0.0,
            AppearancePalette {
                profile: "stellar-emissive",
                base: [1.0, 0.65, 0.24],
                accent: [1.0, 0.65, 0.24],
                bands: 0.0,
                craters: 0.0,
                noise: 0.0,
            },
        ),
        BodyKind::GasGiant => {
            let irradiation_factor = mean_gas_giant_irradiation_factor(body, stellar_luminosity_w);
            // Keep a guaranteed major vortex in the default seed-42 showcase;
            // all other giants retain the regular one-in-five sample chance.
            let ensure_major_storm = system_seed == DEFAULT_SCENARIO_SEED
                && body.id.system.0 == DEFAULT_SCENARIO_SYSTEM_ID
                && matches!(
                    body.id.path,
                    BodyPath::Planet {
                        index: DEFAULT_JOVIAN_PLANET_INDEX
                    }
                );
            let (palette, mut traits) = generate_gas_giant_palette(
                &mut random,
                irradiation_factor,
                gas_settings,
                ensure_major_storm,
            );
            let marbled_style_probability = gas_settings
                .marbled_style_probability
                .map(|probability| probability as f32)
                .unwrap_or_else(|| (0.08 + 0.42 * gas_settings.whimsy) as f32);
            let mut style_random = AppearanceRandom(mix_seed(
                surface_seed(system_seed, body.id, GAS_GIANT_STYLE_APPEARANCE_VERSION)
                    ^ GAS_GIANT_MARBLED_STYLE_SEED_SALT,
            ));
            marbled_style = style_random.range_f32(0.0, 1.0) < marbled_style_probability;
            let mut jet_random = AppearanceRandom(mix_seed(
                surface_seed(
                    system_seed,
                    body.id,
                    GAS_GIANT_JET_PROFILE_APPEARANCE_VERSION,
                ) ^ GAS_GIANT_JET_PROFILE_SEED_SALT,
            ));
            traits.jet_speed_multipliers =
                generate_gas_giant_jet_speed_multipliers(&mut jet_random);
            let (wind_speed_m_s, wind_shear) =
                generate_gas_giant_cloud_wind(&mut random, body, stellar_luminosity_w);
            traits.cloud_wind_speed_m_s = wind_speed_m_s;
            traits.cloud_wind_shear = wind_shear;
            gas_traits = Some(traits);
            (
                if marbled_style {
                    "marbled-cloud-flow"
                } else {
                    palette.profile
                },
                2.0,
                palette,
            )
        }
        BodyKind::RockyPlanet => {
            let palette = match random.next_u64() % 4 {
                0 => AppearancePalette {
                    profile: "basalt",
                    base: [0.31, 0.34, 0.36],
                    accent: [0.45, 0.47, 0.48],
                    bands: 0.0,
                    craters: 0.34,
                    noise: 0.34,
                },
                1 => AppearancePalette {
                    profile: "iron-rust",
                    base: [0.42, 0.28, 0.20],
                    accent: [0.58, 0.42, 0.30],
                    bands: 0.0,
                    craters: 0.38,
                    noise: 0.36,
                },
                2 => AppearancePalette {
                    profile: "dry-silicate",
                    base: [0.50, 0.42, 0.30],
                    accent: [0.65, 0.57, 0.44],
                    bands: 0.0,
                    craters: 0.30,
                    noise: 0.30,
                },
                _ => AppearancePalette {
                    profile: "dark-regolith",
                    base: [0.27, 0.30, 0.33],
                    accent: [0.41, 0.44, 0.46],
                    bands: 0.0,
                    craters: 0.42,
                    noise: 0.33,
                },
            };
            (palette.profile, 1.0, palette)
        }
        BodyKind::RockyMoon => {
            let palette = match random.next_u64() % 3 {
                0 => AppearancePalette {
                    profile: "lunar-regolith",
                    base: [0.39, 0.40, 0.41],
                    accent: [0.56, 0.56, 0.54],
                    bands: 0.0,
                    craters: 0.82,
                    noise: 0.28,
                },
                1 => AppearancePalette {
                    profile: "charcoal-regolith",
                    base: [0.25, 0.27, 0.29],
                    accent: [0.40, 0.42, 0.44],
                    bands: 0.0,
                    craters: 0.92,
                    noise: 0.32,
                },
                _ => AppearancePalette {
                    profile: "warm-regolith",
                    base: [0.42, 0.34, 0.27],
                    accent: [0.57, 0.48, 0.39],
                    bands: 0.0,
                    craters: 0.78,
                    noise: 0.30,
                },
            };
            (palette.profile, 1.0, palette)
        }
        BodyKind::IcyMoon => {
            let palette = match random.next_u64() % 3 {
                0 => AppearancePalette {
                    profile: "blue-ice",
                    base: [0.43, 0.56, 0.66],
                    accent: [0.62, 0.73, 0.79],
                    bands: 0.0,
                    craters: 0.40,
                    noise: 0.23,
                },
                1 => AppearancePalette {
                    profile: "pale-ice",
                    base: [0.62, 0.67, 0.68],
                    accent: [0.76, 0.79, 0.78],
                    bands: 0.0,
                    craters: 0.26,
                    noise: 0.18,
                },
                _ => AppearancePalette {
                    profile: "warm-ice",
                    base: [0.57, 0.49, 0.39],
                    accent: [0.70, 0.63, 0.53],
                    bands: 0.0,
                    craters: 0.31,
                    noise: 0.20,
                },
            };
            (palette.profile, 3.0, palette)
        }
    };

    let mut features = [Vec4::ZERO; SURFACE_FEATURE_COUNT];
    let crater_count = if matches!(
        body.kind,
        BodyKind::RockyPlanet | BodyKind::RockyMoon | BodyKind::IcyMoon
    ) {
        match body.kind {
            BodyKind::RockyPlanet => 24 + (random.next_u64() % 9) as usize,
            BodyKind::RockyMoon => 26 + (random.next_u64() % 7) as usize,
            BodyKind::IcyMoon => 16 + (random.next_u64() % 17) as usize,
            _ => 0,
        }
    } else {
        0
    };
    let major_crater_count = match body.kind {
        BodyKind::RockyPlanet => 6,
        BodyKind::RockyMoon => 7,
        BodyKind::IcyMoon => 4,
        _ => 0,
    };
    for (crater_index, crater) in features.iter_mut().take(crater_count).enumerate() {
        let z = random.range_f32(-1.0, 1.0);
        let longitude = random.range_f32(0.0, std::f32::consts::TAU);
        let horizontal = (1.0 - z * z).sqrt();
        let center = Vec3::new(
            horizontal * longitude.cos(),
            horizontal * longitude.sin(),
            z,
        );
        let radius = if crater_index < major_crater_count {
            random.range_f32(0.075, 0.16)
        } else {
            random.range_f32(0.035, 0.075)
        };
        *crater = center.extend(radius);
    }

    let storm_count = gas_traits.map_or(0, |traits| traits.storm_count);
    let mut storm_profiles = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    let mut storm_flow_profiles = [Vec4::ZERO; MAX_GAS_GIANT_STORMS];
    if gas_traits.is_some() {
        let irradiation_factor = gas_traits.map_or(0.0, |traits| traits.irradiation_factor);
        let white_cloud_bias = gas_white_cloud_bias(palette.base, palette.accent);
        let whimsy = gas_settings.whimsy as f32;
        for (storm_index, feature) in features.iter_mut().take(storm_count).enumerate() {
            let major_storm =
                storm_index == 0 && gas_traits.is_some_and(|traits| traits.has_major_storm);
            let large_storm = major_storm || random.range_f32(0.0, 1.0) < 0.10;
            let z = random.range_f32(-0.72, 0.72);
            let longitude = random.range_f32(0.0, std::f32::consts::TAU);
            let horizontal = (1.0 - z * z).sqrt();
            let center = Vec3::new(
                horizontal * longitude.cos(),
                horizontal * longitude.sin(),
                z,
            );
            let radius = if major_storm {
                random.range_f32(0.145, 0.235)
            } else if large_storm {
                random.range_f32(0.095, 0.17)
            } else if storm_index == 0 {
                random.range_f32(
                    0.04 + irradiation_factor * 0.02,
                    0.075 + irradiation_factor * 0.025,
                )
            } else {
                random.range_f32(0.035, 0.075)
            };
            *feature = center.extend(radius);

            // Vortices are equally likely to be near-round or strongly zonal.
            // Aspect is area-preserving in the shader so changing the shape does
            // not silently change the storm's overall footprint.
            let aspect_ratio = if random.range_f32(0.0, 1.0) < 0.5 {
                random.range_f32(0.88, 1.32)
            } else {
                random.range_f32(1.7, 2.8)
            };
            let edge_softness = if major_storm {
                random.range_f32(0.10, 0.78)
            } else if large_storm {
                random.range_f32(0.14, 0.78)
            } else {
                random.range_f32(0.30, 0.98)
            };
            let irregularity = random.range_f32(0.72, 1.32);
            let prominence = if major_storm {
                random.range_f32(0.98, 1.24)
            } else if large_storm {
                random.range_f32(0.88, 1.28)
            } else {
                random.range_f32(0.68, 1.18)
            };
            storm_profiles[storm_index] =
                Vec4::new(aspect_ratio.sqrt(), edge_softness, irregularity, prominence);

            // The signed integer harmonic keeps the local circulation phase
            // continuous as the parent gas flow wraps through full turns.
            let circulation_sign = if storm_dynamics_random.range_f32(0.0, 1.0) < 0.5 {
                -1.0
            } else {
                1.0
            };
            let circulation_harmonic = storm_dynamics_random.range_f32(1.0, 3.999).floor();
            let circulation_rate = circulation_sign * circulation_harmonic;
            let circulation_strength = if major_storm {
                storm_dynamics_random.range_f32(0.72, 1.0)
            } else if large_storm {
                storm_dynamics_random.range_f32(0.56, 0.88)
            } else {
                storm_dynamics_random.range_f32(0.36, 0.74)
            };
            let white_trail_strength = if major_storm {
                storm_dynamics_random.range_f32(0.32, 0.78)
            } else {
                let white_trail_probability =
                    (0.16 + whimsy * 0.24 + white_cloud_bias).clamp(0.0, 0.9);
                if storm_dynamics_random.range_f32(0.0, 1.0) < white_trail_probability {
                    storm_dynamics_random.range_f32(0.24, 0.76)
                } else {
                    0.0
                }
            };
            let white_core_probability = (0.035
                + whimsy * 0.14
                + white_cloud_bias * 0.4
                + if major_storm { 0.16 } else { 0.0 })
            .clamp(0.0, 0.75);
            let white_core_strength =
                if storm_dynamics_random.range_f32(0.0, 1.0) < white_core_probability {
                    storm_dynamics_random.range_f32(0.30, 0.72)
                } else {
                    0.0
                };
            storm_flow_profiles[storm_index] = Vec4::new(
                circulation_rate,
                circulation_strength,
                white_trail_strength,
                white_core_strength,
            );
        }
    }

    let relief_strength = match body.kind {
        BodyKind::RockyPlanet => random.range_f32(0.85, 1.15),
        BodyKind::RockyMoon => random.range_f32(0.95, 1.25),
        BodyKind::IcyMoon => random.range_f32(0.65, 0.95),
        _ => 0.0,
    };
    let gas_traits = gas_traits.unwrap_or(GasGiantTraits {
        storm_color_srgb: palette.accent,
        storm_colors_srgb: [[0.0; 3]; MAX_GAS_GIANT_STORMS],
        has_major_storm: false,
        band_palette_srgb: [[0.0; 3]; MAX_GAS_GIANT_BANDS],
        band_traits: [[0.0; 4]; MAX_GAS_GIANT_BANDS],
        jet_speed_multipliers: [0.0; MAX_GAS_GIANT_BANDS],
        band_count: 0.0,
        turbulence_strength: 0.0,
        storm_strength: 0.0,
        cloud_relief_strength: 0.0,
        cloud_wind_speed_m_s: 0.0,
        cloud_wind_shear: 0.0,
        cloud_fine_turnover_multiplier: 1.0,
        storm_count: 0,
        irradiation_factor: 0.0,
    });

    SurfaceAppearance {
        version,
        seed,
        profile,
        base_color_srgb: palette.base,
        accent_color_srgb: palette.accent,
        storm_color_srgb: gas_traits.storm_color_srgb,
        storm_colors_srgb: gas_traits.storm_colors_srgb,
        storm_profiles,
        storm_flow_profiles,
        has_major_storm: gas_traits.has_major_storm,
        band_palette_srgb: gas_traits.band_palette_srgb,
        band_traits: gas_traits.band_traits,
        jet_speed_multipliers: gas_traits.jet_speed_multipliers,
        marbled_style,
        shader_kind,
        band_strength: palette.bands,
        crater_strength: palette.craters,
        noise_strength: palette.noise,
        relief_strength,
        crater_count,
        storm_count,
        irradiation_factor: gas_traits.irradiation_factor,
        band_count: gas_traits.band_count,
        turbulence_strength: gas_traits.turbulence_strength,
        storm_strength: gas_traits.storm_strength,
        cloud_relief_strength: gas_traits.cloud_relief_strength,
        cloud_wind_speed_m_s: gas_traits.cloud_wind_speed_m_s,
        cloud_wind_shear: gas_traits.cloud_wind_shear,
        cloud_fine_turnover_multiplier: gas_traits.cloud_fine_turnover_multiplier,
        noise_offset: Vec3::new(
            random.range_f32(-64.0, 64.0),
            random.range_f32(-64.0, 64.0),
            random.range_f32(-64.0, 64.0),
        ),
        features,
    }
}

fn surface_seed(system_seed: u64, body_id: BodyId, version: u32) -> u64 {
    let path_key = match body_id.path {
        BodyPath::Star => 0x11,
        BodyPath::StarCompanion { index } => 0x20 | u64::from(index),
        BodyPath::Planet { index } => 0x30 | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => 0x40 | (u64::from(planet_index) << 8) | u64::from(moon_index),
    };
    mix_seed(
        system_seed
            ^ body_id.system.0.rotate_left(19)
            ^ path_key.rotate_left(37)
            ^ u64::from(version).rotate_left(53),
    )
}

fn mix_seed(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

struct AppearanceRandom(u64);

impl AppearanceRandom {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        mix_seed(self.0)
    }

    fn range_f32(&mut self, minimum: f32, maximum: f32) -> f32 {
        let unit = (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32;
        minimum + (maximum - minimum) * unit
    }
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
    segment_count: usize,
) -> impl Iterator<Item = Vec3> {
    (0..=segment_count).map(move |step| {
        let mean_anomaly = orbit.mean_anomaly_at_epoch_rad
            + std::f64::consts::TAU * step as f64 / segment_count as f64;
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

fn projected_orbit_radius_px(
    orbit_radius: f32,
    orbit_center: Vec3,
    camera_position: Vec3,
    viewport_height: f32,
    vertical_fov_rad: f32,
) -> f32 {
    if !orbit_radius.is_finite()
        || orbit_radius <= 0.0
        || !viewport_height.is_finite()
        || viewport_height <= 0.0
        || !vertical_fov_rad.is_finite()
        || vertical_fov_rad <= 0.0
        || vertical_fov_rad >= std::f32::consts::PI
    {
        return 0.0;
    }

    let camera_distance = orbit_center.distance(camera_position);
    if !camera_distance.is_finite() || camera_distance <= orbit_radius {
        return viewport_height * 4.0;
    }

    // Treat the orbit's apoapsis bound as a sphere to conservatively estimate
    // its on-screen radius. The pixel focal length converts its angular extent
    // into the same screen-space error used to refine the sphere meshes.
    let radius_ratio = (orbit_radius / camera_distance).clamp(0.0, 0.9999);
    let tangent = radius_ratio / (1.0 - radius_ratio * radius_ratio).sqrt();
    let focal_length_px = viewport_height / (2.0 * (vertical_fov_rad * 0.5).tan());
    (tangent * focal_length_px).min(viewport_height * 4.0)
}

fn orbit_line_segment_count(projected_radius_px: f32, eccentricity: f64) -> usize {
    if !projected_radius_px.is_finite() || projected_radius_px <= 0.0 {
        return ORBIT_LINE_MIN_SEGMENTS;
    }

    // For a circular arc, R * (1 - cos(pi / N)) bounds chord sagitta. Add a
    // curvature factor for eccentric ellipses, whose periapsis bends more sharply.
    let screen_radius = f64::from(projected_radius_px.max(1.0));
    let cosine_limit = (1.0 - ORBIT_LINE_MAX_SAGITTA_PX / screen_radius).clamp(-1.0, 1.0);
    let half_segment_angle = cosine_limit.acos();
    let circular_segments = if half_segment_angle > 0.0 {
        (std::f64::consts::PI / half_segment_angle).ceil()
    } else {
        ORBIT_LINE_MAX_SEGMENTS as f64
    };
    let eccentricity = eccentricity.clamp(0.0, 0.999);
    let periapsis_curvature_factor = ((1.0 + eccentricity) / (1.0 - eccentricity).powi(2)).sqrt();
    (circular_segments * periapsis_curvature_factor)
        .ceil()
        .clamp(
            ORBIT_LINE_MIN_SEGMENTS as f64,
            ORBIT_LINE_MAX_SEGMENTS as f64,
        ) as usize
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
