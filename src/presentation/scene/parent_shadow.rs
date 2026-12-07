use super::{appearance::ParentShadowUniform, state::PresentationState};
use crate::universe::{BodyKind, BodyRecord, MAX_STARS, SOLAR_LUMINOSITY_W};
use bevy::prelude::{Query, Vec4};

/// Build the analytic eclipse inputs for a moon's parent planet.
pub(super) fn parent_shadow_uniform(
    kind: BodyKind,
    parent_index: Option<usize>,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> ParentShadowUniform {
    if !matches!(
        kind,
        BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon
    ) {
        return ParentShadowUniform::default();
    }
    let Some(parent_index) = parent_index else {
        return ParentShadowUniform::default();
    };
    let Some(parent_link) = presentation.bodies.get(parent_index) else {
        return ParentShadowUniform::default();
    };
    if !matches!(parent_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant) {
        return ParentShadowUniform::default();
    }
    if body_records.get(parent_link.domain_entity).is_err() {
        return ParentShadowUniform::default();
    }
    let Some(parent_position_display) = presentation.display_positions.get(parent_index).copied()
    else {
        return ParentShadowUniform::default();
    };
    let Some(parent_radius_display) = presentation.display_radii.get(parent_index).copied() else {
        return ParentShadowUniform::default();
    };
    if !parent_radius_display.is_finite() || parent_radius_display <= 0.0 {
        return ParentShadowUniform::default();
    }

    let mut uniform = ParentShadowUniform {
        host_position_radius: parent_position_display.extend(parent_radius_display),
        ..Default::default()
    };
    let mut flux_logs = [f64::NEG_INFINITY; MAX_STARS as usize];
    let mut source_count = 0_usize;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if star_link.kind != BodyKind::Star || source_count == MAX_STARS as usize {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(star_position_display) = presentation.display_positions.get(star_index) else {
            continue;
        };
        let Some(star_radius_display) = presentation.display_radii.get(star_index).copied() else {
            continue;
        };
        let offset_display = *star_position_display - parent_position_display;
        let display_distance = offset_display.length();
        let physical_distance = presentation
            .physical_positions_m
            .get(star_index)
            .zip(presentation.physical_positions_m.get(parent_index))
            .map(|(star, parent)| (*star - *parent).length())
            .unwrap_or_default();
        let luminosity_w = star.luminosity_w.unwrap_or(SOLAR_LUMINOSITY_W);
        if !display_distance.is_finite()
            || display_distance <= 0.0
            || !physical_distance.is_finite()
            || physical_distance <= 0.0
            || !star_radius_display.is_finite()
            || star_radius_display <= 0.0
            || !luminosity_w.is_finite()
            || luminosity_w <= 0.0
        {
            continue;
        }

        let star_angular_radius = (star_radius_display / display_distance)
            .clamp(0.0, 1.0)
            .asin();
        uniform.star_offsets[source_count] = Vec4::new(
            offset_display.x / parent_radius_display,
            offset_display.y / parent_radius_display,
            offset_display.z / parent_radius_display,
            star_angular_radius as f32,
        );
        // Keep relative light strength physical while projecting the shadow
        // through the adaptive display-space geometry used by the camera.
        flux_logs[source_count] = luminosity_w.ln() - 2.0 * physical_distance.ln();
        source_count += 1;
    }

    if source_count == 0 {
        return ParentShadowUniform::default();
    }
    let max_log_flux = flux_logs[..source_count]
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let mut weights = [0.0_f32; MAX_STARS as usize];
    for index in 0..source_count {
        weights[index] = (flux_logs[index] - max_log_flux).exp() as f32;
    }
    let flux_sum = weights[..source_count].iter().sum::<f32>();
    if flux_sum <= 0.0 || !flux_sum.is_finite() {
        return ParentShadowUniform::default();
    }
    for weight in &mut weights[..source_count] {
        *weight /= flux_sum;
    }
    uniform.star_weights = Vec4::new(weights[0], weights[1], weights[2], source_count as f32);
    uniform
}
