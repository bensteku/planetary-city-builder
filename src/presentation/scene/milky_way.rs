use super::{
    interstellar_view::InterstellarViewState, starfield_view::StarfieldViewConfig,
    state::SystemCamera,
};
use super::{
    starfield_dust::{DustCloudMask, transmission},
    starfield_exposure::StarfieldBackgroundMaterialBase,
};
use crate::starfield::{
    StarfieldOffsetM, StarfieldRotation, StarfieldViewInput, fitted_angular_density_ratio,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

const LONGITUDE_SEGMENTS: usize = 360;
const LATITUDE_SEGMENTS: usize = 180;
const MILKY_WAY_BAND_LUMINANCE: f32 = 0.32;
const GALACTIC_CORE_LUMINANCE: f32 = 0.70;
const ALL_SKY_AMBIENT_LUMINANCE: f32 = 0.006;
const DIRECTIONAL_DENSITY_AT_FULL_BAND: f64 = 8.0;
const GALACTIC_CORE_LONGITUDE_SIGMA_DEGREES: f64 = 28.0;
const GALACTIC_CORE_LATITUDE_SIGMA_DEGREES: f64 = 14.0;
/// Unitless fraction mapping the camera far-plane render distance to the sky-sphere radius.
const BACKGROUND_RADIUS_FAR_PLANE_FRACTION: f32 = 0.995;

#[derive(Component)]
pub(super) struct MilkyWayDiffuseLayer {
    mesh: Handle<Mesh>,
    last_view_input: StarfieldViewInput,
    intensity_scale: f32,
}

pub(super) fn spawn_milky_way_layer(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    camera_entity: Entity,
    camera_transform: Transform,
    view_input: StarfieldViewInput,
    intensity_scale: f32,
    dust_masks: [Option<DustCloudMask>; 2],
) {
    let mesh = meshes.add(milky_way_sky_mesh(intensity_scale, &dust_masks));
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        fog_enabled: false,
        unlit: true,
        ..default()
    });
    let starfield_to_system = starfield_to_system_rotation(view_input.system_to_starfield_rotation);
    commands.spawn((
        Name::new("Milky Way diffuse sky"),
        MilkyWayDiffuseLayer {
            mesh: mesh.clone(),
            last_view_input: view_input,
            intensity_scale,
        },
        StarfieldBackgroundMaterialBase::new(Color::WHITE),
        Mesh3d(mesh),
        MeshMaterial3d(material),
        super::interstellar_view::background_render_layers(),
        Transform {
            rotation: camera_transform.rotation.inverse() * starfield_to_system,
            ..default()
        },
        if intensity_scale > 0.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
        NotShadowCaster,
        NoFrustumCulling,
        ChildOf(camera_entity),
    ));
}

pub(super) fn update_milky_way_layer_transform(
    camera: Single<(&Transform, &Projection), (With<SystemCamera>, Without<MilkyWayDiffuseLayer>)>,
    starfield_view: Res<StarfieldViewConfig>,
    view_state: Res<InterstellarViewState>,
    mut layer: Single<
        (&mut MilkyWayDiffuseLayer, &mut Transform),
        (With<MilkyWayDiffuseLayer>, Without<SystemCamera>),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (camera_transform, projection) = *camera;
    let Projection::Perspective(perspective) = projection else {
        return;
    };
    if !perspective.far.is_finite() || perspective.far <= 0.0 {
        return;
    }

    let active_view_input = view_state.transition_starfield_view_input(starfield_view.view_input());
    let (view_input, _) = starfield_view.milky_way_layer_input(active_view_input);
    let starfield_to_system = starfield_to_system_rotation(view_input.system_to_starfield_rotation);
    let (layer_state, layer_transform) = &mut *layer;
    if layer_state.last_view_input != view_input && view_state.source_blend_progress().is_none() {
        if let Some(mut mesh) = meshes.get_mut(&layer_state.mesh) {
            *mesh = milky_way_sky_mesh(
                layer_state.intensity_scale,
                &starfield_view.dust_cloud_masks_at(active_view_input),
            );
        }
        layer_state.last_view_input = view_input;
    }
    layer_transform.rotation = camera_transform.rotation.inverse() * starfield_to_system;
    layer_transform.scale = Vec3::splat(perspective.far * BACKGROUND_RADIUS_FAR_PLANE_FRACTION);
}

fn milky_way_sky_mesh(intensity_scale: f32, dust_masks: &[Option<DustCloudMask>; 2]) -> Mesh {
    let vertex_count = (LONGITUDE_SEGMENTS + 1) * (LATITUDE_SEGMENTS + 1);
    let mut positions = Vec::with_capacity(vertex_count);
    let mut normals = Vec::with_capacity(vertex_count);
    let mut uvs = Vec::with_capacity(vertex_count);
    let mut colors = Vec::with_capacity(vertex_count);
    for latitude_index in 0..=LATITUDE_SEGMENTS {
        let latitude_deg = 90.0 - 180.0 * latitude_index as f64 / LATITUDE_SEGMENTS as f64;
        let latitude_rad = latitude_deg.to_radians();
        let cos_latitude = latitude_rad.cos();
        for longitude_index in 0..=LONGITUDE_SEGMENTS {
            let longitude_deg = 360.0 * longitude_index as f64 / LONGITUDE_SEGMENTS as f64;
            let longitude_rad = longitude_deg.to_radians();
            let direction = Vec3::new(
                (cos_latitude * longitude_rad.cos()) as f32,
                (cos_latitude * longitude_rad.sin()) as f32,
                latitude_rad.sin() as f32,
            );
            positions.push(direction.to_array());
            normals.push(direction.to_array());
            uvs.push([
                longitude_index as f32 / LONGITUDE_SEGMENTS as f32,
                latitude_index as f32 / LATITUDE_SEGMENTS as f32,
            ]);
            let emission_longitude_deg =
                if latitude_index == 0 || latitude_index == LATITUDE_SEGMENTS {
                    0.0
                } else {
                    longitude_deg
                };
            let dust_transmission = transmission(
                dust_masks,
                StarfieldOffsetM::new(
                    f64::from(direction.x),
                    f64::from(direction.y),
                    f64::from(direction.z),
                ),
                f64::INFINITY,
            );
            colors.push(
                (diffuse_emission_color(emission_longitude_deg, latitude_deg, intensity_scale)
                    * dust_transmission)
                    .extend(1.0)
                    .to_array(),
            );
        }
    }

    let mut indices = Vec::with_capacity(LONGITUDE_SEGMENTS * LATITUDE_SEGMENTS * 6);
    let row_width = LONGITUDE_SEGMENTS + 1;
    for latitude_index in 0..LATITUDE_SEGMENTS {
        for longitude_index in 0..LONGITUDE_SEGMENTS {
            let top_left = (latitude_index * row_width + longitude_index) as u32;
            let top_right = top_left + 1;
            let bottom_left = top_left + row_width as u32;
            let bottom_right = bottom_left + 1;
            indices.extend([
                top_left,
                bottom_left,
                top_right,
                top_right,
                bottom_left,
                bottom_right,
            ]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn diffuse_emission_color(longitude_deg: f64, latitude_deg: f64, intensity_scale: f32) -> Vec3 {
    let density_ratio = fitted_angular_density_ratio(longitude_deg, latitude_deg).max(0.0);
    let band_weight = (density_ratio / DIRECTIONAL_DENSITY_AT_FULL_BAND)
        .clamp(0.0, 1.0)
        .sqrt() as f32;
    let center_longitude_deg = longitude_deg.min(360.0 - longitude_deg);
    let center_longitude_sigma = center_longitude_deg / GALACTIC_CORE_LONGITUDE_SIGMA_DEGREES;
    let center_latitude_sigma = latitude_deg / GALACTIC_CORE_LATITUDE_SIGMA_DEGREES;
    let core_weight =
        (-0.5 * (center_longitude_sigma.powi(2) + center_latitude_sigma.powi(2))).exp() as f32;
    let luminance = ALL_SKY_AMBIENT_LUMINANCE
        + MILKY_WAY_BAND_LUMINANCE * band_weight
        + GALACTIC_CORE_LUMINANCE * core_weight;
    let cool_band_color = Vec3::new(0.56, 0.64, 0.80);
    let warmer_core_color = Vec3::new(0.86, 0.67, 0.46);
    cool_band_color.lerp(warmer_core_color, core_weight * 0.65) * (luminance * intensity_scale)
}

fn starfield_to_system_rotation(rotation: StarfieldRotation) -> Quat {
    Quat::from_xyzw(
        -rotation.x as f32,
        -rotation.y as f32,
        -rotation.z as f32,
        rotation.w as f32,
    )
    .normalize()
}
