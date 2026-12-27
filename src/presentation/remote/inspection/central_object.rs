use serde_json::{Value, json};

use crate::presentation::scene::{CentralObjectPresentationInput, NeutronStarPulsarProfile};

pub(super) fn central_object_presentation_json(
    input: Option<CentralObjectPresentationInput>,
    pulsar_profile: Option<NeutronStarPulsarProfile>,
    elapsed_seconds: f64,
) -> Option<Value> {
    input.map(|object| {
        let pulsar_surface = pulsar_profile.map(|profile| {
            json!({
                "presentation_spin_axis_system": profile.spin_axis_system.to_array(),
                "magnetic_axis_system_at_epoch": profile.magnetic_axis_system_at_epoch.to_array(),
                "hotspot_centers_system_at_current_time": profile
                    .hotspot_centers_at_elapsed_seconds(elapsed_seconds)
                    .map(|axis| axis.to_array()),
                "spin_axis_tilt_rad": profile.spin_axis_tilt_rad,
                "magnetic_obliquity_rad": profile.magnetic_obliquity_rad,
                "beam_half_angle_rad": profile.beam_half_angle_rad,
                "hotspot_angular_radius_rad": profile.hotspot_angular_radius_rad,
                "hotspot_strengths": profile.hotspot_strengths,
                "hotspot_halo_strengths": profile.hotspot_halo_strengths,
                "hotspot_shape_elongations": profile.hotspot_shape_elongations,
                "hotspot_shape_orientations_rad": profile.hotspot_shape_orientations_rad,
                "presentation_spin_period_simulation_s": profile.presentation_spin_period_simulation_s,
                "presentation_spin_direction": profile.presentation_spin_direction,
                "maximum_planetary_inclination_rad": profile.maximum_planetary_inclination_rad,
                "beam_clearance_margin_rad": profile.beam_clearance_margin_rad,
                "minimum_beam_plane_clearance_rad": profile.minimum_beam_plane_clearance_rad,
                "beam_geometry_safe": profile.beam_geometry_safe
            })
        });
        let emission_source = if object.kind == crate::universe::BodyKind::BlackHole {
            if object.black_hole_accretion_disk.is_some() {
                "accretion_disk"
            } else {
                "none"
            }
        } else {
            "intrinsic"
        };
        json!({
            "object_kind": object.kind.as_str(),
            "profile_version": object.profile_version,
            "profile_seed": object.profile_seed,
            "mass_kg": object.mass_kg,
            "physical_radius_m": object.physical_radius_m,
            "intrinsic_luminosity_w": object.intrinsic_luminosity_w,
            "effective_temperature_k": object.effective_temperature_k,
            "effective_temperature_source": if object.effective_temperature_k.is_some() {
                "derived_from_intrinsic_luminosity_and_radius"
            } else {
                "not_applicable_no_photosphere"
            },
            "emitted_luminosity_w": object.emitted_luminosity_w,
            "presentation_illumination_luminosity_w": object.presentation_illumination_luminosity_w,
            "emission_source": emission_source,
            "black_hole_accretion_disk": object.black_hole_accretion_disk,
            "pulsar_surface": pulsar_surface
        })
    })
}
