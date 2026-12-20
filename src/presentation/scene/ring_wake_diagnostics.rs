use super::appearance::{RING_MOON_MINIMUM_SEMIAXIS_DISPLAY_UNITS, RingMoonWakeUniform};
use super::ring_wakes::RingPlaneContactSection;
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
    pub(in crate::presentation) scale_match_weight: f32,
    pub(in crate::presentation) scale_tolerance: f64,
    pub(in crate::presentation) plane_alignment_dot: Option<f64>,
    pub(in crate::presentation) inclination_from_ring_rad: Option<f64>,
    pub(in crate::presentation) signed_ring_plane_distance_host_radii: Option<f64>,
    pub(in crate::presentation) ring_normal_velocity_m_s: Option<f64>,
    pub(in crate::presentation) inclined_node_intersects_dense_ring: Option<bool>,
    pub(in crate::presentation) ascending_node_radius_host_radii: Option<f64>,
    pub(in crate::presentation) descending_node_radius_host_radii: Option<f64>,
    pub(in crate::presentation) ascending_node_position_host_radii: Option<[f64; 3]>,
    pub(in crate::presentation) descending_node_position_host_radii: Option<[f64; 3]>,
    pub(in crate::presentation) ascending_node_relative_velocity_m_s: Option<[f64; 3]>,
    pub(in crate::presentation) descending_node_relative_velocity_m_s: Option<[f64; 3]>,
    pub(in crate::presentation) ascending_node_normal_velocity_m_s: Option<f64>,
    pub(in crate::presentation) descending_node_normal_velocity_m_s: Option<f64>,
    pub(in crate::presentation) ascending_node_previous_time_seconds: Option<f64>,
    pub(in crate::presentation) ascending_node_next_time_seconds: Option<f64>,
    pub(in crate::presentation) descending_node_previous_time_seconds: Option<f64>,
    pub(in crate::presentation) descending_node_next_time_seconds: Option<f64>,
    pub(in crate::presentation) ring_plane_contact_section: Option<RingPlaneContactSection>,
    pub(in crate::presentation) ring_local_position_display_units: Option<[f64; 3]>,
    pub(in crate::presentation) ring_local_position_host_radii: Option<[f64; 3]>,
    pub(in crate::presentation) spin_axis_ring_local: Option<[f64; 3]>,
    pub(in crate::presentation) proxy_equatorial_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) proxy_polar_semiaxis_host_radii: Option<f64>,
    pub(in crate::presentation) current_orbital_radius_host_radii: Option<f64>,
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
    pub(in crate::presentation) relative_speed_reference_m_s: Option<f64>,
    pub(in crate::presentation) speed_response_factor: Option<f64>,
    pub(in crate::presentation) refill_time_orbits: Option<f64>,
    pub(in crate::presentation) refill_length_host_radii: Option<f64>,
    pub(in crate::presentation) camera_distance_to_wake_support_host_radii: Option<f64>,
    pub(in crate::presentation) close_particle_weight: f32,
    pub(in crate::presentation) ring_plane_distance_weight: f32,
    pub(in crate::presentation) effective_reach_host_radii: Option<f64>,
    pub(in crate::presentation) wake_weight: f32,
    pub(in crate::presentation) shader_uniform_center_display_units: Option<[f32; 3]>,
    pub(in crate::presentation) shader_uniform_semiaxes_display_units: Option<[f32; 2]>,
    pub(in crate::presentation) shader_uniform_refill_length_display_units: Option<f32>,
    pub(in crate::presentation) shader_uniform_clearance_geometry_display_units: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_clearance_profile: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_motion_axis: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_contact_section_display_units: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_basis: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_geometry_display_units: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_wing_flow: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_response_profile: Option<[f32; 4]>,
    pub(in crate::presentation) shader_uniform_site_profile: Option<[f32; 4]>,
    pub(in crate::presentation) shader_wake_support_radius_display_units: Option<f32>,
    pub(in crate::presentation) shader_proxy_diameter_display_units: Option<f32>,
    pub(in crate::presentation) shader_proxy_diameter_px_spherical_estimate: Option<f32>,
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
            scale_match_weight: 0.0,
            scale_tolerance: super::ring_wakes::PHYSICAL_SCALE_TOLERANCE,
            plane_alignment_dot: None,
            inclination_from_ring_rad: None,
            signed_ring_plane_distance_host_radii: None,
            ring_normal_velocity_m_s: None,
            inclined_node_intersects_dense_ring: None,
            ascending_node_radius_host_radii: None,
            descending_node_radius_host_radii: None,
            ascending_node_position_host_radii: None,
            descending_node_position_host_radii: None,
            ascending_node_relative_velocity_m_s: None,
            descending_node_relative_velocity_m_s: None,
            ascending_node_normal_velocity_m_s: None,
            descending_node_normal_velocity_m_s: None,
            ascending_node_previous_time_seconds: None,
            ascending_node_next_time_seconds: None,
            descending_node_previous_time_seconds: None,
            descending_node_next_time_seconds: None,
            ring_plane_contact_section: None,
            ring_local_position_display_units: None,
            ring_local_position_host_radii: None,
            spin_axis_ring_local: None,
            proxy_equatorial_semiaxis_host_radii: None,
            proxy_polar_semiaxis_host_radii: None,
            current_orbital_radius_host_radii: None,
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
            relative_speed_reference_m_s: None,
            speed_response_factor: None,
            refill_time_orbits: None,
            refill_length_host_radii: None,
            camera_distance_to_wake_support_host_radii: None,
            close_particle_weight: 0.0,
            ring_plane_distance_weight: 0.0,
            effective_reach_host_radii: None,
            wake_weight: 0.0,
            shader_uniform_center_display_units: None,
            shader_uniform_semiaxes_display_units: None,
            shader_uniform_refill_length_display_units: None,
            shader_uniform_clearance_geometry_display_units: None,
            shader_uniform_clearance_profile: None,
            shader_uniform_motion_axis: None,
            shader_uniform_contact_section_display_units: None,
            shader_uniform_wing_basis: None,
            shader_uniform_wing_geometry_display_units: None,
            shader_uniform_wing_flow: None,
            shader_uniform_response_profile: None,
            shader_uniform_site_profile: None,
            shader_wake_support_radius_display_units: None,
            shader_proxy_diameter_display_units: None,
            shader_proxy_diameter_px_spherical_estimate: None,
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
        let proxy_radius_display = equatorial_axis.max(polar_axis);
        let support_radius_display = uniform.shape_reach.w.max(proxy_radius_display);
        self.shader_uniform_center_display_units =
            Some(uniform.center_weight.truncate().to_array());
        self.shader_uniform_semiaxes_display_units = Some([equatorial_axis, polar_axis]);
        self.shader_uniform_refill_length_display_units = Some(uniform.shape_reach.z);
        self.shader_uniform_clearance_geometry_display_units =
            Some(uniform.clearance_geometry.to_array());
        self.shader_uniform_clearance_profile = Some(uniform.clearance_profile.to_array());
        self.shader_uniform_motion_axis = Some(uniform.motion_axis.to_array());
        self.shader_uniform_contact_section_display_units =
            Some(uniform.contact_section.to_array());
        self.shader_uniform_wing_basis = Some(uniform.wing_basis.to_array());
        self.shader_uniform_wing_geometry_display_units = Some(uniform.wing_geometry.to_array());
        self.shader_uniform_wing_flow = Some(uniform.wing_flow.to_array());
        self.shader_uniform_response_profile = Some(uniform.response_profile.to_array());
        self.shader_uniform_site_profile = Some(uniform.site_profile.to_array());
        self.shader_wake_support_radius_display_units = Some(support_radius_display);
        self.shader_proxy_diameter_display_units = Some(proxy_radius_display * 2.0);
        self.shader_proxy_diameter_px_spherical_estimate = spherical_diameter_pixels_estimate(
            proxy_radius_display,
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
