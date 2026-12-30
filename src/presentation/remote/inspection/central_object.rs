use serde_json::{Value, json};

use crate::presentation::scene::{
    AccretionDiskVisualProfile, CentralObjectPresentationInput, NeutronStarPulsarProfile,
};

pub(super) fn central_object_presentation_json(
    input: Option<CentralObjectPresentationInput>,
    pulsar_profile: Option<NeutronStarPulsarProfile>,
    elapsed_seconds: f64,
    system_pan_radius_display_units: f32,
    presentation_radius_display_units: f32,
    rendered_disk_outer_radius_display_units: Option<f32>,
) -> Option<Value> {
    input.map(|object| {
        let accretion_disk_visual = AccretionDiskVisualProfile::from_central_object(object).map(
            |profile| {
                let outer_radius_display_units = rendered_disk_outer_radius_display_units
                    .unwrap_or_else(|| {
                        profile.outer_radius_display_units(
                            system_pan_radius_display_units,
                            presentation_radius_display_units,
                        )
                    });
                json!({
                    "visual_profile_seed": profile.seed,
                    "disk_plane_normal_system": object.accretion_disk.map(|disk| disk.pole_system),
                    "outer_radius_display_units": outer_radius_display_units,
                    "inner_radius_display_units": profile.inner_radius_display_units(outer_radius_display_units),
                    "thickness_display_units": profile.thickness_display_units(outer_radius_display_units),
                    "relative_extent_fraction": profile.relative_extent,
                    "inner_radius_fraction": profile.inner_radius_fraction,
                    "thickness_fraction": profile.thickness_fraction,
                    "turbulence_strength": profile.turbulence_strength,
                    "presentation_rotation_period_simulation_s": profile.rotation_period_simulation_s,
                    "phase_at_epoch_rad": profile.phase_at_epoch_rad,
                    "render_emission_gain": profile.emission_gain,
                    "outer_color_srgb": profile.outer_color_srgb,
                    "inner_color_srgb": profile.inner_color_srgb,
                    "eddington_fraction": profile.eddington_fraction,
                    "lensing_model": if profile.lensing_strength > 0.0 {
                        "approximate bent-ray far-side disk sampling"
                    } else {
                        "none"
                    },
                    "lensing_strength": profile.lensing_strength,
                    "shadow_radius_display_units": outer_radius_display_units
                        * profile.shadow_radius_fraction,
                    "lensing_proxy_half_height_fraction": profile.lensing_proxy_half_height_fraction,
                    "physical_geometry_status": "physical scale maps the physical outer radius directly; adaptive and presentation envelopes remain inside every planetary periapsis"
                })
            },
        );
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
                "beam_style": if profile.beam_visibility_strength > 0.4 {
                    "bright_composite"
                } else {
                    "faint_magnetic_trace"
                },
                "beam_visibility_strength": profile.beam_visibility_strength,
                "beam_max_phase_delay_periods": profile.beam_max_phase_delay_periods,
                "beam_max_phase_delay_simulation_s": profile.presentation_spin_period_simulation_s
                    * profile.beam_max_phase_delay_periods,
                "beam_dither_seed_phase_rad": profile.beam_phase_offset_rad,
                "beam_irregularity_fraction_of_half_angle": profile.beam_irregularity_fraction,
                "beam_length_multiplier": profile.beam_length_multiplier,
                "beam_length_display_units": profile.beam_length_display_units(
                    system_pan_radius_display_units,
                    presentation_radius_display_units,
                ),
                "beam_strands_per_pole": 3,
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
            if object.accretion_disk.is_some() {
                "accretion_disk"
            } else {
                "none"
            }
        } else if object.kind == crate::universe::BodyKind::NeutronStar
            && object.accretion_disk.is_some()
        {
            "intrinsic_plus_accretion_disk"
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
            "accretion_disk": object.accretion_disk,
            "accretion_disk_source": object.accretion_disk.map(|disk| disk.source),
            "accretion_disk_inner_radius_m": object
                .accretion_disk
                .map(|disk| disk.inner_radius_m),
            "accretion_disk_outer_radius_m": object
                .accretion_disk
                .map(|disk| disk.outer_radius_m),
            "accretion_disk_luminosity_w": object
                .accretion_disk
                .map(|disk| disk.bolometric_luminosity_w),
            "accretion_disk_visual": accretion_disk_visual,
            "pulsar_surface": pulsar_surface
        })
    })
}
