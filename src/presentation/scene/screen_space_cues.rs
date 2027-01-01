mod mesh;
mod point_source;

use self::mesh::{
    CueRenderView, append_point_source_cue, clear_point_source_cues, clip_to_screen,
    finish_point_source_cues, reset_point_source_cues,
};
use self::point_source::{
    DistantPointSourceRenderInputs, PointSourceIdentity, PointSourceRenderInput,
};
use super::stellar_eclipse::{
    CameraEclipseView, STAR_POINT_FADE_START_DIAMETER_PX, stellar_point_visibility_from_camera,
};
use super::{
    appearance::{
        AccretionDiskVisualProfile, SolarMappedMaterial, StarSurfaceMaterial,
        brown_dwarf_spectrum_color_srgb, central_object_presentation_input,
        star_presentation_input,
    },
    interstellar_view::InterstellarViewState,
    navigation::vertical_fov,
    starfield_exposure::StarfieldExposureState,
    state::{PresentationState, PrimaryWindowSingle, SceneCameraSingle},
    unresolved_visibility::is_inside_view_clip,
};
use crate::presentation::{DisplayScale, actions::PresentationViewMode};
use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, GeneratedSystemMetadata, SOLAR_LUMINOSITY_W,
};
use bevy::prelude::*;

pub(super) use mesh::{ScreenSpaceCueMesh, ScreenSpaceCueScratch, spawn_screen_space_cue_mesh};
#[allow(unused_imports)]
pub(in crate::presentation) use point_source::{
    DistantPointSourceRenderInputs as DistantCueInputs, PointSourceIdentity as CueSourceIdentity,
    PointSourceRenderInput as CueRenderInput, SyntheticStarPointMapping, actual_system_point_input,
    fixture_star_point_input, synthetic_star_linear_intensity, synthetic_star_point_input,
};

pub(in crate::presentation) const STAR_POINT_FADE_END_DIAMETER_PX: f32 = 1.5;
const STAR_POINT_DISTANCE_ATTENUATION_EXPONENT: f64 = 0.125;
const STAR_POINT_INTENSITY_SCALE: f64 = 1.5;
const MIN_STAR_POINT_INTENSITY: f64 = 0.025;
const MAX_STAR_POINT_INTENSITY: f64 = 8.0;
/// Render-space reference distance equal to 1 AU under Physical scale; not a physical conversion
/// for Adaptive or Presentation coordinates.
const STAR_POINT_REFERENCE_DISTANCE_DISPLAY_UNITS: f64 =
    ASTRONOMICAL_UNIT_M / DisplayScale::METERS_PER_DISPLAY_UNIT;
pub(in crate::presentation) const STAR_POINT_CUE_DIAMETER_PX: f32 = 1.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_screen_space_cues(
    camera: SceneCameraSingle,
    window: PrimaryWindowSingle,
    cue_mesh: Single<&Mesh3d, With<ScreenSpaceCueMesh>>,
    metadata: Res<GeneratedSystemMetadata>,
    view_state: Res<InterstellarViewState>,
    distant_sources: Res<DistantPointSourceRenderInputs>,
    mut exposure: ResMut<StarfieldExposureState>,
    body_records: Query<&BodyRecord>,
    mut presentation: ResMut<PresentationState>,
    mut solar_materials: ResMut<Assets<SolarMappedMaterial>>,
    mut star_materials: ResMut<Assets<StarSurfaceMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut scratch: Local<ScreenSpaceCueScratch>,
) {
    let (camera, camera_global_transform, projection) = *camera;
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    reset_point_source_cues(&mut scratch);
    exposure.background_cues_rendered = 0;
    for body in &mut presentation.bodies {
        body.stellar_point_cue_linear_intensity = 0.0;
        body.stellar_camera_visibility = 1.0;
    }
    if viewport.x == 0 || viewport.y == 0 {
        clear_point_source_cues(&cue_mesh, &mut meshes, &mut scratch);
        return;
    }

    let camera_transform = camera_global_transform.compute_transform();
    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let camera_right = camera_transform.rotation * Vec3::X;
    let camera_up = camera_transform.rotation * Vec3::Y;
    let camera_to_world = Mat4::from(camera_transform.compute_affine().inverse());
    let clip_from_world = camera.clip_from_view() * camera_to_world;
    let eclipse_view = CameraEclipseView {
        position: camera_position,
        forward: camera_forward,
        clip_from_world,
        viewport,
    };
    let tangent_half_fov = (vertical_fov(projection) * 0.5).tan();
    if !tangent_half_fov.is_finite() || tangent_half_fov <= 0.0 {
        clear_point_source_cues(&cue_mesh, &mut meshes, &mut scratch);
        return;
    }
    let cue_view = CueRenderView {
        camera_position,
        camera_forward,
        camera_right,
        camera_up,
        clip_from_world,
        viewport,
        tangent_half_fov,
    };

    if view_state.mode != PresentationViewMode::Interstellar {
        for body_index in 0..presentation.bodies.len() {
            let body = &presentation.bodies[body_index];
            let body_id = body.body_id;
            let body_kind = body.kind;
            let domain_entity = body.domain_entity;
            let marker_alpha = body.unresolved_marker_alpha;
            let projected_diameter_px = body.projected_diameter_px;
            let stellar_point_cue_weight = body.stellar_point_cue_weight;
            let stellar_mesh_emission_weight = body.stellar_mesh_emission_weight;
            let star_surface_material = body.star_surface_material.clone();
            let appearance_color_srgb = body.appearance.base_color_srgb;
            let radial_extent = presentation
                .orbit_bounds
                .get(body_index)
                .copied()
                .unwrap_or(body.presentation_radius);
            let reveal_weight = view_state.body_reveal_weight(
                body_id,
                body_kind,
                radial_extent,
                presentation.system_pan_radius,
            );
            let marker_alpha = marker_alpha * reveal_weight;
            let stellar_point_cue_weight = stellar_point_cue_weight * reveal_weight;
            let Some(&center) = presentation.display_positions.get(body_index) else {
                continue;
            };
            let Some(&body_radius) = presentation.display_radii.get(body_index) else {
                continue;
            };
            let depth = (center - camera_position).dot(camera_forward);
            if !depth.is_finite() || depth <= 0.0 || !body_radius.is_finite() || body_radius <= 0.0
            {
                continue;
            }
            if !projected_diameter_px.is_finite() || projected_diameter_px <= 0.0 {
                continue;
            }
            let clip_center = clip_from_world * center.extend(1.0);
            if !is_inside_view_clip(clip_center) {
                continue;
            }

            let is_luminous_center = matches!(
                body_kind,
                BodyKind::Star
                    | BodyKind::BrownDwarf
                    | BodyKind::WhiteDwarf
                    | BodyKind::NeutronStar
                    | BodyKind::BlackHole
            );
            let (cue_weight, cue_intensity, cue_color, cue_diameter_px) = if is_luminous_center {
                let Ok(star_record) = body_records.get(domain_entity) else {
                    continue;
                };
                let Some((luminosity_w, emission_color_srgb)) =
                    point_source_cue_inputs(body_kind, metadata.seed, star_record)
                else {
                    continue;
                };
                let display_distance = camera_position.distance(center);
                let eclipse_visibility = stellar_point_visibility_from_camera(
                    body_index,
                    clip_to_screen(clip_center, viewport),
                    depth,
                    &presentation,
                    eclipse_view,
                );
                let visible_mesh_weight = stellar_mesh_emission_weight * eclipse_visibility;
                if let Some(material_handle) = star_surface_material
                    && let Some(mut material) = star_materials.get_mut(&material_handle)
                {
                    material.extension.params.lod.w = visible_mesh_weight;
                }
                if matches!(body_kind, BodyKind::BrownDwarf | BodyKind::NeutronStar)
                    && let Some(material_handle) = presentation.bodies[body_index].material.clone()
                    && let Some(mut material) = solar_materials.get_mut(&material_handle)
                {
                    material.extension.params.illumination.z = visible_mesh_weight;
                }
                presentation.bodies[body_index].stellar_camera_visibility = eclipse_visibility;
                presentation.bodies[body_index].stellar_mesh_emission_weight = visible_mesh_weight;
                let intensity = stellar_point_cue_intensity(luminosity_w, display_distance)
                    * eclipse_visibility;
                presentation.bodies[body_index].stellar_point_cue_linear_intensity = intensity;
                if stellar_point_cue_weight <= 0.0 || intensity <= 0.0 {
                    continue;
                }
                (
                    stellar_point_cue_weight,
                    intensity,
                    linear_color(emission_color_srgb),
                    STAR_POINT_CUE_DIAMETER_PX,
                )
            } else {
                if !marker_alpha.is_finite() || marker_alpha <= 0.0 {
                    continue;
                }
                (
                    marker_alpha,
                    1.0,
                    linear_color(appearance_color_srgb),
                    super::unresolved_visibility::UNRESOLVED_MARKER_DIAMETER_PX,
                )
            };

            let Some(to_camera) = (camera_position - center).try_normalize() else {
                continue;
            };
            let marker_center = center + to_camera * (body_radius * 1.05 + depth * 1.0e-5);
            let Some(input) = PointSourceRenderInput::new(
                PointSourceIdentity::SystemBody(body_id),
                marker_center,
                cue_color,
                cue_weight * cue_intensity,
                cue_diameter_px,
            ) else {
                continue;
            };
            append_point_source_cue(input, cue_view, &mut scratch);
        }
    }

    let mut rendered_distant_cues = 0;
    if exposure.gain > 0.0 {
        for mut input in distant_sources
            .inputs
            .iter()
            .copied()
            .take(distant_sources.maximum_candidates_examined)
        {
            if rendered_distant_cues >= distant_sources.maximum_rendered_cues {
                break;
            }
            input.linear_intensity *= exposure.gain;
            if input.linear_intensity < exposure.minimum_visible_intensity {
                continue;
            }
            rendered_distant_cues +=
                usize::from(append_point_source_cue(input, cue_view, &mut scratch));
        }
    }
    exposure.background_cues_rendered = rendered_distant_cues;

    finish_point_source_cues(&cue_mesh, &mut meshes, &mut scratch, camera_forward);
}

fn point_source_cue_inputs(
    body_kind: BodyKind,
    system_seed: u64,
    body: &BodyRecord,
) -> Option<(f64, [f32; 3])> {
    match body_kind {
        BodyKind::Star => {
            let star = star_presentation_input(system_seed, body)?;
            Some((star.luminosity_w, star.blackbody_color_srgb))
        }
        BodyKind::BrownDwarf => {
            let central_object = central_object_presentation_input(system_seed, body)?;
            let luminosity_w = central_object.emitted_luminosity_w?;
            let temperature_k = central_object.effective_temperature_k?;
            Some((luminosity_w, brown_dwarf_spectrum_color_srgb(temperature_k)))
        }
        BodyKind::WhiteDwarf | BodyKind::NeutronStar => {
            let central_object = central_object_presentation_input(system_seed, body)?;
            let luminosity_w = central_object.presentation_illumination_luminosity_w?;
            Some((luminosity_w, central_object.display_color_srgb()))
        }
        BodyKind::BlackHole => {
            let central_object = central_object_presentation_input(system_seed, body)?;
            let luminosity_w = central_object.presentation_illumination_luminosity_w?;
            let disk_profile = AccretionDiskVisualProfile::from_central_object(central_object)?;
            Some((luminosity_w, disk_profile.inner_color_srgb))
        }
        _ => None,
    }
}

pub(super) fn stellar_emission_weights(projected_diameter_px: f32) -> (f32, f32) {
    if !projected_diameter_px.is_finite() {
        return (1.0, 0.0);
    }
    let mesh_weight = smoothstep01(
        (projected_diameter_px - STAR_POINT_FADE_START_DIAMETER_PX)
            / (STAR_POINT_FADE_END_DIAMETER_PX - STAR_POINT_FADE_START_DIAMETER_PX),
    );
    (mesh_weight, 1.0 - mesh_weight)
}

pub(super) fn stellar_point_cue_intensity(
    luminosity_w: f64,
    view_distance_display_units: f32,
) -> f32 {
    if !luminosity_w.is_finite()
        || luminosity_w <= 0.0
        || !view_distance_display_units.is_finite()
        || view_distance_display_units <= 0.0
    {
        return 0.0;
    }
    // This is a render-space attenuation heuristic. It is not photometric flux outside Physical scale.
    let log_relative_intensity = (luminosity_w / SOLAR_LUMINOSITY_W).ln()
        + 2.0
            * (STAR_POINT_REFERENCE_DISTANCE_DISPLAY_UNITS.ln()
                - f64::from(view_distance_display_units).ln());
    let log_intensity = STAR_POINT_INTENSITY_SCALE.ln()
        + STAR_POINT_DISTANCE_ATTENUATION_EXPONENT * log_relative_intensity;
    log_intensity
        .clamp(MIN_STAR_POINT_INTENSITY.ln(), MAX_STAR_POINT_INTENSITY.ln())
        .exp() as f32
}

fn linear_color(color_srgb: [f32; 3]) -> Vec3 {
    let color = Color::srgb(color_srgb[0], color_srgb[1], color_srgb[2]).to_linear();
    Vec3::new(color.red, color.green, color.blue)
}

fn smoothstep01(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::mesh::{empty_cue_mesh, world_half_size_for_pixels};
    use super::{stellar_emission_weights, stellar_point_cue_intensity};
    use crate::universe::SOLAR_LUMINOSITY_W;
    use bevy::{mesh::VertexAttributeValues, prelude::Mesh};

    #[test]
    fn stellar_mesh_and_point_emission_fade_complementarily() {
        assert_eq!(stellar_emission_weights(0.5), (0.0, 1.0));
        assert_eq!(stellar_emission_weights(1.5), (1.0, 0.0));
        let (mesh_weight, point_weight) = stellar_emission_weights(1.0);
        assert!((mesh_weight - 0.5).abs() < 1.0e-6);
        assert!((mesh_weight + point_weight - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn stellar_point_intensity_is_finite_distance_aware_and_clamped() {
        let near = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W, 15.0);
        let far = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W, 9_000_000.0);
        let bright = stellar_point_cue_intensity(SOLAR_LUMINOSITY_W * 1.0e30, 15.0);
        assert!(near.is_finite() && far.is_finite() && bright.is_finite());
        assert!(near > far && far > 0.0);
        assert!(bright <= 8.0);
        assert_eq!(stellar_point_cue_intensity(f64::NAN, 1.0), 0.0);
    }

    #[test]
    fn screen_cue_half_extent_matches_requested_pixel_diameter() {
        let half_extent = world_half_size_for_pixels(100.0, 0.5, 1.0, 500.0);
        assert!((half_extent - 0.1).abs() < 1.0e-6);
    }

    #[test]
    fn empty_cue_mesh_has_vertices_but_only_degenerate_triangles() {
        let mesh = empty_cue_mesh();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("cue mesh must contain float3 positions");
        };
        assert_eq!(positions.len(), 4);
        assert!(positions.iter().all(|position| *position == positions[0]));
    }
}
