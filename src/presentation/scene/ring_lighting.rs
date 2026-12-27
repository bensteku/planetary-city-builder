use super::{
    appearance::{
        RingLightingUniform, StellarShadowUniform, presentation_illumination_luminosity_w,
    },
    state::PresentationState,
    stellar_shadow::source_center_visibility,
};
use crate::presentation::DisplayScale;
use crate::universe::{
    ASTRONOMICAL_UNIT_M, BodyRecord, MAX_STARS, RingSystemProfile, SOLAR_LUMINOSITY_W,
};
use bevy::math::DVec3;
use bevy::prelude::{Color, Query, Vec4};

const MAX_RINGSHINE_IRRADIANCE: f64 = 4.0;
// Surface-albedo modulation in the host shader preserves cloud detail while
// this multiplier keeps the average night-side fill legible.
// The shader integrates reflected light over the ring's solid angle. This
// art-direction scale compensates for the simplified Lambertian response and
// remains visible in inspection as the gain used by the current presentation.
const BASE_RINGSHINE_GAIN: f32 = 8.0;

pub(super) fn ring_lighting_uniform(
    profile: &RingSystemProfile,
    host: &BodyRecord,
    host_position_m: DVec3,
    host_lighting_gain: f32,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
    stellar_shadows: &StellarShadowUniform,
) -> RingLightingUniform {
    let host_radius_m = host.radius_m.max(1.0);
    let linear_color = Color::srgb(
        profile.color_srgb[0],
        profile.color_srgb[1],
        profile.color_srgb[2],
    )
    .to_linear();
    let mut uniform = RingLightingUniform {
        profile: Vec4::new(
            (profile.inner_radius_m / host_radius_m) as f32,
            (profile.outer_radius_m / host_radius_m) as f32,
            profile.normal_optical_depth,
            0.0,
        ),
        color: Vec4::new(linear_color.red, linear_color.green, linear_color.blue, 1.0),
        plane_normal: DVec3::from_array(host.spin.pole_system)
            .normalize_or_zero()
            .as_vec3()
            .extend(0.0),
        host_position_radius: Vec4::new(
            ((host_position_m.x - presentation.render_frame.origin_physical_m.x)
                / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32,
            ((host_position_m.y - presentation.render_frame.origin_physical_m.y)
                / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32,
            ((host_position_m.z - presentation.render_frame.origin_physical_m.z)
                / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32,
            (host_radius_m / DisplayScale::METERS_PER_DISPLAY_UNIT) as f32,
        ),
        seed: bevy::prelude::UVec4::new(
            profile.seed as u32,
            (profile.seed >> 32) as u32,
            profile.version,
            0,
        ),
        ..Default::default()
    };

    for (target, gap) in uniform.gaps.iter_mut().zip(profile.gaps.iter().take(4)) {
        *target = Vec4::new(
            gap.inner_fraction,
            gap.outer_fraction,
            gap.residual_optical_depth,
            1.0,
        );
    }

    let mut flux_logs = [f64::NEG_INFINITY; MAX_STARS as usize];
    let mut irradiance_ratio = 0.0_f64;
    let mut source_count = 0_usize;
    for (star_index, star_link) in presentation.bodies.iter().enumerate() {
        if !star_link.kind.is_system_center() || source_count == MAX_STARS as usize {
            continue;
        }
        let Ok(star) = body_records.get(star_link.domain_entity) else {
            continue;
        };
        let Some(star_position_m) = presentation.physical_positions_m.get(star_index) else {
            continue;
        };
        let offset_m = *star_position_m - host_position_m;
        let distance_m = offset_m.length();
        let Some(luminosity_w) = presentation_illumination_luminosity_w(star) else {
            continue;
        };
        if !distance_m.is_finite()
            || distance_m <= 0.0
            || !luminosity_w.is_finite()
            || luminosity_w <= 0.0
        {
            continue;
        }

        let source_index = source_count;
        source_count += 1;
        let star_angular_radius = (star.radius_m / distance_m).clamp(0.0, 1.0).asin();
        let host_radius_units = offset_m / host_radius_m;
        uniform.star_offsets[source_index] = Vec4::new(
            host_radius_units.x as f32,
            host_radius_units.y as f32,
            host_radius_units.z as f32,
            star_angular_radius as f32,
        );

        // Use the same candidate set as the annulus material so ringshine does
        // not remain bright when another body or ring blocks a stellar source.
        let visibility = source_center_visibility(stellar_shadows, source_index);
        if !visibility.is_finite() || visibility <= 0.0 {
            continue;
        }
        let relative_flux_log = luminosity_w.ln()
            - SOLAR_LUMINOSITY_W.ln()
            - 2.0 * (distance_m.ln() - ASTRONOMICAL_UNIT_M.ln())
            + f64::from(visibility).ln();
        flux_logs[source_index] = relative_flux_log;
        irradiance_ratio += relative_flux_log
            .clamp(-60.0, MAX_RINGSHINE_IRRADIANCE.ln())
            .exp();
    }

    if source_count > 0 {
        let max_log_flux = flux_logs[..source_count]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let normalized_fluxes: [f32; MAX_STARS as usize] = std::array::from_fn(|index| {
            if index >= source_count || !flux_logs[index].is_finite() {
                0.0
            } else {
                (flux_logs[index] - max_log_flux).exp() as f32
            }
        });
        let flux_sum = normalized_fluxes.iter().sum::<f32>();
        if flux_sum > 0.0 && flux_sum.is_finite() {
            uniform.star_weights = Vec4::new(
                normalized_fluxes[0] / flux_sum,
                normalized_fluxes[1] / flux_sum,
                normalized_fluxes[2] / flux_sum,
                source_count as f32,
            );
        }
    }

    let illumination_gain = f64::from(host_lighting_gain.clamp(1.0, 4.0));
    uniform.profile.w = BASE_RINGSHINE_GAIN
        * (irradiance_ratio.min(MAX_RINGSHINE_IRRADIANCE) as f32)
        * illumination_gain as f32;
    uniform
}
