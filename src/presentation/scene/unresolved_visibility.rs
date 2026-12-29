use super::{
    appearance::presentation_illumination_luminosity_w, state::PresentationState,
    stellar_eclipse::stellar_source_visibility_fraction,
};
use crate::universe::{ASTRONOMICAL_UNIT_M, BodyKind, BodyRecord, SOLAR_LUMINOSITY_W};
use bevy::math::DVec3;
use bevy::prelude::*;

pub(in crate::presentation) const UNRESOLVED_MARKER_DIAMETER_PX: f32 = 1.5;
pub(in crate::presentation) const MAX_UNRESOLVED_BODY_DIAMETER_PX: f32 = 1.0;
pub(in crate::presentation) const FULL_MARKER_BODY_DIAMETER_PX: f32 = 0.5;
// Relative to a fully illuminated white pixel under one solar luminosity at 1 AU.
pub(in crate::presentation) const MIN_MARKER_PIXEL_FLUX: f64 = 0.0002;
pub(in crate::presentation) const FULL_MARKER_PIXEL_FLUX: f64 = 0.02;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::presentation) enum UnresolvedMarkerEvaluationStatus {
    #[default]
    NotEvaluated,
    CentralObject,
    InvalidProjectedDiameter,
    Resolved,
    OutsideView,
    MissingPosition,
    DegenerateCameraDirection,
    NegligibleUpperBound,
    Evaluated,
    NonFiniteFlux,
}

impl UnresolvedMarkerEvaluationStatus {
    #[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
    pub(in crate::presentation) const fn as_str(self) -> &'static str {
        match self {
            Self::NotEvaluated => "not_evaluated",
            Self::CentralObject => "central_object",
            Self::InvalidProjectedDiameter => "invalid_projected_diameter",
            Self::Resolved => "resolved",
            Self::OutsideView => "outside_view",
            Self::MissingPosition => "missing_position",
            Self::DegenerateCameraDirection => "degenerate_camera_direction",
            Self::NegligibleUpperBound => "negligible_upper_bound",
            Self::Evaluated => "evaluated",
            Self::NonFiniteFlux => "non_finite_flux",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct UnresolvedMarkerEstimate {
    pub(super) reflected_pixel_flux_estimate: f32,
    pub(super) conservative_upper_bound_pixel_flux_estimate: f32,
    pub(super) marker_alpha: f32,
    pub(super) evaluation_status: UnresolvedMarkerEvaluationStatus,
    pub(super) detailed_star_evaluations: u8,
}

pub(super) fn is_inside_depth_clip(clip_position: Vec4) -> bool {
    clip_position.is_finite()
        && clip_position.w > 0.0
        && clip_position.z >= 0.0
        && clip_position.z <= clip_position.w
}

pub(super) fn is_inside_view_clip(clip_position: Vec4) -> bool {
    is_inside_depth_clip(clip_position) && is_inside_viewport_clip(clip_position)
}

pub(super) fn is_inside_viewport_clip(clip_position: Vec4) -> bool {
    clip_position.is_finite()
        && clip_position.w > 0.0
        && clip_position.x.abs() <= clip_position.w
        && clip_position.y.abs() <= clip_position.w
}

pub(super) fn evaluate_unresolved_marker(
    body_index: usize,
    projected_diameter_px: f32,
    camera_display_position: Vec3,
    clip_from_world: Mat4,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> UnresolvedMarkerEstimate {
    let Some(body_link) = presentation.bodies.get(body_index) else {
        return UnresolvedMarkerEstimate::default();
    };
    if let Some(status) = early_evaluation_status(body_link.kind, projected_diameter_px) {
        return estimate_with_status(status);
    }
    let Some(&body_display_position) = presentation.display_positions.get(body_index) else {
        return estimate_with_status(UnresolvedMarkerEvaluationStatus::MissingPosition);
    };
    let Some(&body_physical_position_m) = presentation.physical_positions_m.get(body_index) else {
        return estimate_with_status(UnresolvedMarkerEvaluationStatus::MissingPosition);
    };
    if !body_display_position.is_finite() || !body_physical_position_m.is_finite() {
        return estimate_with_status(UnresolvedMarkerEvaluationStatus::MissingPosition);
    }
    if !is_inside_viewport_clip(clip_from_world * body_display_position.extend(1.0)) {
        return estimate_with_status(UnresolvedMarkerEvaluationStatus::OutsideView);
    }
    if (camera_display_position - body_display_position)
        .try_normalize()
        .is_none()
    {
        return estimate_with_status(UnresolvedMarkerEvaluationStatus::DegenerateCameraDirection);
    }
    let projected_area_px = projected_disk_area_px(projected_diameter_px);
    // A unit reflectance and fully illuminated Lambert phase bound the current sRGB proxy.
    let relative_irradiance_upper_bound =
        relative_irradiance_upper_bound(body_physical_position_m, presentation, body_records);
    let conservative_upper_bound = relative_irradiance_upper_bound.and_then(|irradiance| {
        conservative_flux_upper_bound(
            projected_area_px,
            f64::from(body_link.lighting_gain.max(0.0)),
            irradiance,
        )
    });
    if let Some(upper_bound) = conservative_upper_bound
        && is_negligible_upper_bound(upper_bound)
    {
        return UnresolvedMarkerEstimate {
            conservative_upper_bound_pixel_flux_estimate: upper_bound.min(1.0e6) as f32,
            evaluation_status: UnresolvedMarkerEvaluationStatus::NegligibleUpperBound,
            ..Default::default()
        };
    }

    let (reflected_pixel_flux_estimate, detailed_star_evaluations) = reflected_pixel_flux(
        body_index,
        projected_diameter_px,
        camera_display_position,
        presentation,
        body_records,
    );
    if !reflected_pixel_flux_estimate.is_finite() {
        return UnresolvedMarkerEstimate {
            conservative_upper_bound_pixel_flux_estimate: finite_flux_for_inspection(
                conservative_upper_bound,
            ),
            evaluation_status: UnresolvedMarkerEvaluationStatus::NonFiniteFlux,
            detailed_star_evaluations,
            ..Default::default()
        };
    }

    UnresolvedMarkerEstimate {
        reflected_pixel_flux_estimate: reflected_pixel_flux_estimate as f32,
        conservative_upper_bound_pixel_flux_estimate: finite_flux_for_inspection(
            conservative_upper_bound,
        ),
        marker_alpha: marker_alpha(projected_diameter_px, reflected_pixel_flux_estimate),
        evaluation_status: UnresolvedMarkerEvaluationStatus::Evaluated,
        detailed_star_evaluations,
    }
}

/// Approximate screen-integrated reflected emission for a body at any projected size.
/// The returned value is a presentation brightness-pixel proxy, not measured radiance.
pub(super) fn estimate_reflected_pixel_flux(
    body_index: usize,
    projected_diameter_px: f32,
    camera_display_position: Vec3,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f32 {
    reflected_pixel_flux(
        body_index,
        projected_diameter_px,
        camera_display_position,
        presentation,
        body_records,
    )
    .0 as f32
}

fn reflected_pixel_flux(
    body_index: usize,
    projected_diameter_px: f32,
    camera_display_position: Vec3,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> (f64, u8) {
    let Some(body_link) = presentation.bodies.get(body_index) else {
        return (0.0, 0);
    };
    if body_link.kind.is_system_center() || !projected_diameter_px.is_finite() {
        return (0.0, 0);
    }
    let Some(&body_display_position) = presentation.display_positions.get(body_index) else {
        return (0.0, 0);
    };
    let Some(&body_physical_position_m) = presentation.physical_positions_m.get(body_index) else {
        return (0.0, 0);
    };
    let Some(to_camera) = (camera_display_position - body_display_position).try_normalize() else {
        return (0.0, 0);
    };

    let mut phase_weighted_irradiance = 0.0_f64;
    let mut detailed_star_evaluations = 0_u8;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if !star_link.kind.is_system_center() {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(luminosity_w) = presentation_illumination_luminosity_w(star) else {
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
        detailed_star_evaluations = detailed_star_evaluations.saturating_add(1);
        let phase_cosine = f64::from(to_star.dot(to_camera).clamp(-1.0, 1.0));
        let phase_angle = phase_cosine.acos();
        let lambert_phase = (phase_angle.sin()
            + (std::f64::consts::PI - phase_angle) * phase_cosine)
            / std::f64::consts::PI;
        let physical_distance_m = body_physical_position_m
            .distance(star_physical_position_m)
            .max(1.0);
        let relative_irradiance = (luminosity_w / SOLAR_LUMINOSITY_W)
            * (ASTRONOMICAL_UNIT_M / physical_distance_m).powi(2)
            * stellar_source_visibility_fraction(
                star_index,
                body_physical_position_m,
                presentation,
                body_records,
            );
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
    let flux = reflectance_proxy
        * phase_weighted_irradiance
        * f64::from(body_link.lighting_gain.max(0.0))
        * projected_disk_area_px(projected_diameter_px);
    if !flux.is_finite() {
        (f64::NAN, detailed_star_evaluations)
    } else {
        (flux.clamp(0.0, 1.0e6), detailed_star_evaluations)
    }
}

fn early_evaluation_status(
    body_kind: BodyKind,
    projected_diameter_px: f32,
) -> Option<UnresolvedMarkerEvaluationStatus> {
    if body_kind.is_system_center() {
        Some(UnresolvedMarkerEvaluationStatus::CentralObject)
    } else if !projected_diameter_px.is_finite() || projected_diameter_px <= 0.0 {
        Some(UnresolvedMarkerEvaluationStatus::InvalidProjectedDiameter)
    } else if projected_diameter_px >= MAX_UNRESOLVED_BODY_DIAMETER_PX {
        Some(UnresolvedMarkerEvaluationStatus::Resolved)
    } else {
        None
    }
}

fn estimate_with_status(status: UnresolvedMarkerEvaluationStatus) -> UnresolvedMarkerEstimate {
    UnresolvedMarkerEstimate {
        evaluation_status: status,
        ..Default::default()
    }
}

fn relative_irradiance_upper_bound(
    body_physical_position_m: DVec3,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<f64> {
    let mut irradiance_sum = 0.0_f64;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if !star_link.kind.is_system_center() {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(luminosity_w) = presentation_illumination_luminosity_w(star) else {
            continue;
        };
        let Some(&star_position_m) = presentation.physical_positions_m.get(star_index) else {
            continue;
        };
        if !star_position_m.is_finite() {
            return None;
        }
        if !luminosity_w.is_finite() || luminosity_w < 0.0 {
            return None;
        }
        let distance_m = body_physical_position_m.distance(star_position_m).max(1.0);
        if !distance_m.is_finite() {
            return None;
        }
        let relative_irradiance = (luminosity_w / SOLAR_LUMINOSITY_W)
            * (ASTRONOMICAL_UNIT_M / distance_m).powi(2)
            * stellar_source_visibility_fraction(
                star_index,
                body_physical_position_m,
                presentation,
                body_records,
            );
        if !relative_irradiance.is_finite() {
            return None;
        }
        irradiance_sum += relative_irradiance;
        if !irradiance_sum.is_finite() {
            return None;
        }
    }
    Some(irradiance_sum)
}

fn projected_disk_area_px(projected_diameter_px: f32) -> f64 {
    std::f64::consts::PI * f64::from(projected_diameter_px).powi(2) * 0.25
}

fn conservative_flux_upper_bound(
    projected_area_px: f64,
    lighting_gain: f64,
    relative_irradiance: f64,
) -> Option<f64> {
    let upper_bound = projected_area_px * lighting_gain * relative_irradiance;
    upper_bound.is_finite().then_some(upper_bound)
}

fn is_negligible_upper_bound(upper_bound: f64) -> bool {
    upper_bound.is_finite() && upper_bound <= MIN_MARKER_PIXEL_FLUX
}

fn finite_flux_for_inspection(flux: Option<f64>) -> f32 {
    flux.filter(|value| value.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0e6) as f32
}

fn marker_alpha(projected_diameter_px: f32, reflected_pixel_flux_estimate: f64) -> f32 {
    if projected_diameter_px >= MAX_UNRESOLVED_BODY_DIAMETER_PX {
        return 0.0;
    }
    let flux_weight = smoothstep01(
        (reflected_pixel_flux_estimate - MIN_MARKER_PIXEL_FLUX)
            / (FULL_MARKER_PIXEL_FLUX - MIN_MARKER_PIXEL_FLUX),
    );
    let subpixel_weight = smoothstep01(
        f64::from(MAX_UNRESOLVED_BODY_DIAMETER_PX - projected_diameter_px)
            / f64::from(MAX_UNRESOLVED_BODY_DIAMETER_PX - FULL_MARKER_BODY_DIAMETER_PX),
    );
    flux_weight * subpixel_weight
}

fn smoothstep01(value: f64) -> f32 {
    let amount = value.clamp(0.0, 1.0) as f32;
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::{
        FULL_MARKER_PIXEL_FLUX, UnresolvedMarkerEvaluationStatus, conservative_flux_upper_bound,
        early_evaluation_status, is_inside_depth_clip, is_negligible_upper_bound, marker_alpha,
    };
    use crate::universe::BodyKind;
    use bevy::math::Vec4;

    #[test]
    fn unresolved_marker_depth_accepts_only_the_reverse_z_clip_interval() {
        assert!(is_inside_depth_clip(Vec4::new(0.0, 0.0, 1.0, 1.0)));
        assert!(is_inside_depth_clip(Vec4::new(0.0, 0.0, 0.0, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, -0.01, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, 1.01, 1.0)));
        assert!(!is_inside_depth_clip(Vec4::new(0.0, 0.0, 0.5, 0.0)));
    }

    #[test]
    fn reflected_marker_rejects_central_objects_invalid_sizes_and_resolved_bodies_early() {
        assert_eq!(
            early_evaluation_status(BodyKind::Star, 0.25),
            Some(UnresolvedMarkerEvaluationStatus::CentralObject)
        );
        assert_eq!(
            early_evaluation_status(BodyKind::RockyPlanet, f32::NAN),
            Some(UnresolvedMarkerEvaluationStatus::InvalidProjectedDiameter)
        );
        assert_eq!(
            early_evaluation_status(BodyKind::RockyMoon, 0.0),
            Some(UnresolvedMarkerEvaluationStatus::InvalidProjectedDiameter)
        );
        assert_eq!(
            early_evaluation_status(BodyKind::RockyPlanet, 1.0),
            Some(UnresolvedMarkerEvaluationStatus::Resolved)
        );
        assert_eq!(early_evaluation_status(BodyKind::RockyMoon, 0.5), None);
    }

    #[test]
    fn conservative_flux_gate_skips_negligible_bound_and_keeps_bright_candidate() {
        let negligible = conservative_flux_upper_bound(0.01, 1.0, 0.01).unwrap();
        let bright = conservative_flux_upper_bound(0.1, 4.0, 1.0).unwrap();
        assert!(is_negligible_upper_bound(negligible));
        assert!(!is_negligible_upper_bound(bright));
        assert!(!is_negligible_upper_bound(f64::INFINITY));
        assert!(marker_alpha(0.5, FULL_MARKER_PIXEL_FLUX) > 0.0);
    }
}
