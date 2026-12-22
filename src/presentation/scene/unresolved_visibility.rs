use super::navigation::vertical_fov;
use super::state::PresentationState;
use crate::universe::{ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, SOLAR_LUMINOSITY_W};
use bevy::prelude::*;

pub(in crate::presentation) const UNRESOLVED_MARKER_DIAMETER_PX: f32 = 1.5;
pub(in crate::presentation) const MAX_UNRESOLVED_BODY_DIAMETER_PX: f32 = 1.0;
pub(in crate::presentation) const FULL_MARKER_BODY_DIAMETER_PX: f32 = 0.5;
// Relative to a fully illuminated white pixel under one solar luminosity at 1 AU.
pub(in crate::presentation) const MIN_MARKER_PIXEL_FLUX: f64 = 0.0002;
pub(in crate::presentation) const FULL_MARKER_PIXEL_FLUX: f64 = 0.02;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct UnresolvedMarkerEstimate {
    pub(super) reflected_pixel_flux_estimate: f32,
    pub(super) marker_alpha: f32,
}

pub(super) fn draw_unresolved_markers(
    camera: &Camera,
    camera_transform: &GlobalTransform,
    projection: &Projection,
    viewport_height: f32,
    presentation: &PresentationState,
    gizmos: &mut Gizmos<'_, '_>,
) {
    if viewport_height <= 0.0 {
        return;
    }
    let camera_transform = camera_transform.compute_transform();
    let camera_position = camera_transform.translation;
    let camera_forward = camera_transform.rotation * Vec3::NEG_Z;
    let camera_right = camera_transform.rotation * Vec3::X;
    let camera_up = camera_transform.rotation * Vec3::Y;
    let clip_from_world =
        camera.clip_from_view() * Mat4::from(camera_transform.compute_affine().inverse());
    let tangent_half_fov = (vertical_fov(projection) * 0.5).tan();

    for (index, body) in presentation.bodies.iter().enumerate() {
        if body.unresolved_marker_alpha <= 0.0 {
            continue;
        }
        let Some(&center) = presentation.display_positions.get(index) else {
            continue;
        };
        let Some(&body_radius) = presentation.display_radii.get(index) else {
            continue;
        };
        let clip_center = clip_from_world * center.extend(1.0);
        if !clip_center.is_finite()
            || clip_center.w <= 0.0
            || clip_center.x.abs() > clip_center.w
            || clip_center.y.abs() > clip_center.w
        {
            continue;
        }
        let depth = (center - camera_position).dot(camera_forward);
        if depth <= 0.0 {
            continue;
        }
        let Some(to_camera) = (camera_position - center).try_normalize() else {
            continue;
        };
        let marker_center = center + to_camera * (body_radius * 1.05 + depth * 1.0e-5);
        let clip_marker_center = clip_from_world * marker_center.extend(1.0);
        if !is_inside_depth_clip(clip_marker_center) {
            continue;
        }
        let marker_half_length =
            depth * tangent_half_fov * UNRESOLVED_MARKER_DIAMETER_PX / viewport_height;
        let color = Color::srgba(
            body.appearance.base_color_srgb[0],
            body.appearance.base_color_srgb[1],
            body.appearance.base_color_srgb[2],
            body.unresolved_marker_alpha,
        );
        gizmos.line(
            marker_center - camera_right * marker_half_length,
            marker_center + camera_right * marker_half_length,
            color,
        );
        gizmos.line(
            marker_center - camera_up * marker_half_length,
            marker_center + camera_up * marker_half_length,
            color,
        );
    }
}

fn is_inside_depth_clip(clip_position: Vec4) -> bool {
    clip_position.is_finite()
        && clip_position.w > 0.0
        && clip_position.z >= 0.0
        && clip_position.z <= clip_position.w
}

pub(super) fn evaluate_unresolved_marker(
    body_index: usize,
    projected_diameter_px: f32,
    camera_display_position: Vec3,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> UnresolvedMarkerEstimate {
    let Some(body_link) = presentation.bodies.get(body_index) else {
        return UnresolvedMarkerEstimate::default();
    };
    if body_link.kind == BodyKind::Star || !projected_diameter_px.is_finite() {
        return UnresolvedMarkerEstimate::default();
    }
    let Some(&body_display_position) = presentation.display_positions.get(body_index) else {
        return UnresolvedMarkerEstimate::default();
    };
    let Some(&body_physical_position_m) = presentation.physical_positions_m.get(body_index) else {
        return UnresolvedMarkerEstimate::default();
    };
    let Some(to_camera) = (camera_display_position - body_display_position).try_normalize() else {
        return UnresolvedMarkerEstimate::default();
    };

    let mut phase_weighted_irradiance = 0.0_f64;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if star_link.kind != BodyKind::Star {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(&star_display_position) = presentation.display_positions.get(star_index) else {
            continue;
        };
        let Some(&star_physical_position_m) = presentation.physical_positions_m.get(star_index)
        else {
            continue;
        };
        let Some(to_star) = (star_display_position - body_display_position).try_normalize() else {
            continue;
        };
        let phase_cosine = f64::from(to_star.dot(to_camera).clamp(-1.0, 1.0));
        let phase_angle = phase_cosine.acos();
        let lambert_phase = (phase_angle.sin()
            + (std::f64::consts::PI - phase_angle) * phase_cosine)
            / std::f64::consts::PI;
        let physical_distance_m = body_physical_position_m
            .distance(star_physical_position_m)
            .max(1.0);
        let relative_irradiance = (star.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W)
            / SOLAR_LUMINOSITY_W)
            * (ASTRONOMICAL_UNIT_M / physical_distance_m).powi(2);
        phase_weighted_irradiance += relative_irradiance * lambert_phase.max(0.0);
    }

    // The generated palette is a visual reflectance proxy; it is not an authored albedo.
    let base_color = Color::srgb(
        body_link.appearance.base_color_srgb[0],
        body_link.appearance.base_color_srgb[1],
        body_link.appearance.base_color_srgb[2],
    )
    .to_linear();
    let reflectance_proxy = 0.2126 * f64::from(base_color.red)
        + 0.7152 * f64::from(base_color.green)
        + 0.0722 * f64::from(base_color.blue);
    let projected_area_px =
        std::f64::consts::PI * f64::from(projected_diameter_px.max(0.0)).powi(2) * 0.25;
    let reflected_pixel_flux_estimate = reflectance_proxy
        * phase_weighted_irradiance
        * f64::from(body_link.lighting_gain.max(0.0))
        * projected_area_px;
    if !reflected_pixel_flux_estimate.is_finite() {
        return UnresolvedMarkerEstimate::default();
    }

    let marker_alpha = if projected_diameter_px < MAX_UNRESOLVED_BODY_DIAMETER_PX {
        let flux_weight = smoothstep01(
            (reflected_pixel_flux_estimate - MIN_MARKER_PIXEL_FLUX)
                / (FULL_MARKER_PIXEL_FLUX - MIN_MARKER_PIXEL_FLUX),
        );
        let subpixel_weight = smoothstep01(
            f64::from(MAX_UNRESOLVED_BODY_DIAMETER_PX - projected_diameter_px)
                / f64::from(MAX_UNRESOLVED_BODY_DIAMETER_PX - FULL_MARKER_BODY_DIAMETER_PX),
        );
        flux_weight * subpixel_weight
    } else {
        0.0
    };
    UnresolvedMarkerEstimate {
        reflected_pixel_flux_estimate: reflected_pixel_flux_estimate.clamp(0.0, 1.0e6) as f32,
        marker_alpha,
    }
}

fn smoothstep01(value: f64) -> f32 {
    let amount = value.clamp(0.0, 1.0) as f32;
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::is_inside_depth_clip;
    use bevy::math::Vec4;

    #[test]
    fn unresolved_marker_depth_accepts_only_the_reverse_z_clip_interval() {
        assert!(is_inside_depth_clip(Vec4::new(0.0, 0.0, 1.0, 1.0)));
        assert!(is_inside_depth_clip(Vec4::new(0.0, 0.0, 0.0, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, -0.01, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, 1.01, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, 0.5, 0.0)));
    }
}
