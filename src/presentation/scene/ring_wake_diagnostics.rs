use super::appearance::{
    RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS, RING_MOON_OVALOID_CLEAR_SOFT_EDGE,
    RingMoonWakeUniform,
};
use crate::universe::BodyId;
use bevy::prelude::Vec3;

#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(feature = "dev-control"), allow(dead_code))]
pub(in crate::presentation) struct RingWakeDiagnostics {
    pub(in crate::presentation) candidate_body_id: Option<BodyId>,
    pub(in crate::presentation) eligible: bool,
    pub(in crate::presentation) reason: &'static str,
    pub(in crate::presentation) orbital_scale_factor: Option<f64>,
    pub(in crate::presentation) host_radius_scale_factor: Option<f64>,
    pub(in crate::presentation) moon_radius_scale_factor: Option<f64>,
    pub(in crate::presentation) scale_deviation: Option<f64>,
    pub(in crate::presentation) scale_tolerance: f64,
    pub(in crate::presentation) plane_alignment_dot: Option<f64>,
    pub(in crate::presentation) ring_local_position_display_units: Option<[f64; 3]>,
    pub(in crate::presentation) ring_local_position_host_radii: Option<[f64; 3]>,
    pub(in crate::presentation) spin_axis_ring_local: Option<[f64; 3]>,
    pub(in crate::presentation) proxy_equatorial_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) proxy_polar_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) hill_radius_host_radii: Option<f64>,
    pub(in crate::presentation) hill_extension_host_radii: Option<f64>,
    pub(in crate::presentation) leading_clearance_host_radii: Option<f64>,
    pub(in crate::presentation) trailing_clearance_host_radii: Option<f64>,
    pub(in crate::presentation) cross_track_clearance_host_radii: Option<f64>,
    pub(in crate::presentation) wing_radial_start_host_radii: Option<f64>,
    pub(in crate::presentation) wing_radial_end_host_radii: Option<f64>,
    pub(in crate::presentation) wing_half_width_host_radii: Option<f64>,
    pub(in crate::presentation) wing_length_host_radii: Option<f64>,
    pub(in crate::presentation) relative_velocity_m_s: Option<[f64; 3]>,
    pub(in crate::presentation) relative_speed_m_s: Option<f64>,
    pub(in crate::presentation) camera_distance_to_wake_support_host_radii: Option<f64>,
    pub(in crate::presentation) close_particle_weight: f32,
    pub(in crate::presentation) effective_reach_host_radii: Option<f64>,
    pub(in crate::presentation) wake_weight: f32,
    pub(in crate::presentation) shader_uniform_center_display_units: Option<[f32; 3]>,
    pub(in crate::presentation) shader_uniform_semiaxes_display_units: Option<[f32; 2]>,
    pub(in crate::presentation) shader_uniform_clearing_semiaxes_display_units: Option<[f32; 2]>,
    pub(in crate::presentation) shader_uniform_clearance_geometry_display_units: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_clearance_profile: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_motion_axis: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_basis: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_geometry_display_units: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_flow: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_strength: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_profile: Option<[f32; 4]>,
    pub(in crate::presentation) shader_wake_support_radius_display_units: Option<f32>,
    pub(in crate::presentation) shader_full_clear_diameter_display_units: Option<f32>,
    pub(in crate::presentation) shader_soft_edge_diameter_display_units: Option<f32>,
    pub(in crate::presentation) shader_full_clear_diameter_px_spherical_estimate: Option<f32>,
    pub(in crate::presentation) shader_soft_edge_diameter_px_spherical_estimate: Option<f32>,
    pub(in crate::presentation) shader_wake_support_diameter_px_spherical_estimate: Option<f32>,
    pub(in crate::presentation) shader_slot_selected: bool,
    pub(in crate::presentation) high_motion_suppression_evaluated: bool,
    pub(in crate::presentation) high_motion_suppressed: bool,
}

impl Default for RingWakeDiagnostics {
    fn default() -> Self {
        Self {
            candidate_body_id: None,
            eligible: false,
            reason: "no_ring_intersecting_minor_moon",
            orbital_scale_factor: None,
            host_radius_scale_factor: None,
            moon_radius_scale_factor: None,
            scale_deviation: None,
            scale_tolerance: super::ring_wakes::PHYSICAL_SCALE_TOLERANCE,
            plane_alignment_dot: None,
            ring_local_position_display_units: None,
            ring_local_position_host_radii: None,
            spin_axis_ring_local: None,
            proxy_equatorial_semiaxis_host_radii: None,
            proxy_polar_semiaxis_host_radii: None,
            hill_radius_host_radii: None,
            hill_extension_host_radii: None,
            leading_clearance_host_radii: None,
            trailing_clearance_host_radii: None,
            cross_track_clearance_host_radii: None,
            wing_radial_start_host_radii: None,
            wing_radial_end_host_radii: None,
            wing_half_width_host_radii: None,
            wing_length_host_radii: None,
            relative_velocity_m_s: None,
            relative_speed_m_s: None,
            camera_distance_to_wake_support_host_radii: None,
            close_particle_weight: 0.0,
            effective_reach_host_radii: None,
            wake_weight: 0.0,
            shader_uniform_center_display_units: None,
            shader_uniform_semiaxes_display_units: None,
            shader_uniform_clearing_semiaxes_display_units: None,
            shader_uniform_clearance_geometry_display_units: None,
            shader_uniform_clearance_profile: None,
            shader_uniform_motion_axis: None,
            shader_uniform_wing_basis: None,
            shader_uniform_wing_geometry_display_units: None,
            shader_uniform_wing_flow: None,
            shader_uniform_wing_strength: None,
            shader_uniform_wing_profile: None,
            shader_wake_support_radius_display_units: None,
            shader_full_clear_diameter_display_units: None,
            shader_soft_edge_diameter_display_units: None,
            shader_full_clear_diameter_px_spherical_estimate: None,
            shader_soft_edge_diameter_px_spherical_estimate: None,
            shader_wake_support_diameter_px_spherical_estimate: None,
            shader_slot_selected: false,
            high_motion_suppression_evaluated: false,
            high_motion_suppressed: false,
        }
    }
}

impl RingWakeDiagnostics {
    pub(super) fn record_shader_uniform(
        &mut self,
        uniform: RingMoonWakeUniform,
        center_display: Vec3,
        camera_display_position: Vec3,
        camera_view_direction: Vec3,
        focal_pixels: f32,
    ) {
        let equatorial_axis = uniform
            .shape_reach
            .x
            .max(RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS);
        let polar_axis = uniform
            .shape_reach
            .y
            .max(RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS);
        let head_radius_display = equatorial_axis.max(polar_axis);
        let soft_edge_radius_display =
            head_radius_display * (1.0 + RING_MOON_OVALOID_CLEAR_SOFT_EDGE);
        let support_radius_display = uniform.shape_reach.w.max(head_radius_display);
        self.shader_uniform_center_display_units =
            Some(uniform.center_weight.truncate().to_array());
        self.shader_uniform_semiaxes_display_units = Some([equatorial_axis, polar_axis]);
        self.shader_uniform_clearing_semiaxes_display_units = Some([equatorial_axis, polar_axis]);
        self.shader_uniform_clearance_geometry_display_units =
            Some(uniform.clearance_geometry.to_array());
        self.shader_uniform_clearance_profile = Some(uniform.clearance_profile.to_array());
        self.shader_uniform_motion_axis = Some(uniform.motion_axis.to_array());
        self.shader_uniform_wing_basis = Some(uniform.wing_basis.to_array());
        self.shader_uniform_wing_geometry_display_units = Some(uniform.wing_geometry.to_array());
        self.shader_uniform_wing_flow = Some(uniform.wing_flow.to_array());
        self.shader_uniform_wing_strength = Some(uniform.wing_strength.to_array());
        self.shader_uniform_wing_profile = Some(uniform.wing_profile.to_array());
        self.shader_wake_support_radius_display_units = Some(support_radius_display);
        self.shader_full_clear_diameter_display_units = Some(head_radius_display * 2.0);
        self.shader_soft_edge_diameter_display_units = Some(soft_edge_radius_display * 2.0);
        self.shader_full_clear_diameter_px_spherical_estimate = spherical_diameter_pixels_estimate(
            head_radius_display,
            center_display,
            camera_display_position,
            camera_view_direction,
            focal_pixels,
        );
        self.shader_soft_edge_diameter_px_spherical_estimate = spherical_diameter_pixels_estimate(
            soft_edge_radius_display,
            center_display,
            camera_display_position,
            camera_view_direction,
            focal_pixels,
        );
        self.shader_wake_support_diameter_px_spherical_estimate =
            spherical_diameter_pixels_estimate(
                support_radius_display,
                center_display,
                camera_display_position,
                camera_view_direction,
                focal_pixels,
            );
    }
}

fn spherical_diameter_pixels_estimate(
    radius_display: f32,
    center_display: Vec3,
    camera_display_position: Vec3,
    camera_view_direction: Vec3,
    focal_pixels: f32,
) -> Option<f32> {
    let depth = (center_display - camera_display_position).dot(camera_view_direction);
    if !depth.is_finite()
        || !radius_display.is_finite()
        || !focal_pixels.is_finite()
        || focal_pixels <= 0.0
        || depth <= radius_display
    {
        return None;
    }
    let tangent_half_angle =
        radius_display / (depth * depth - radius_display * radius_display).sqrt();
    Some((2.0 * focal_pixels * tangent_half_angle).max(0.0))
}
