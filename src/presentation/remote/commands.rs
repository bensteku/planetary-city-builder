use bevy::ecs::system::In;
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::actions::{ACTION_SCHEMA_VERSION, ActionQueue, ActionRequest, ScenarioRequest};
use super::super::scene::{
    ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR, HILL_EXTENSION_MULTIPLIER, INCLINATION_FADE_SINE,
    INCLINED_WAKE_TUNING, MAX_HILL_EXTENSION_RING_WIDTH_FRACTION, MAX_WAKE_REFILL_FLOW_SCALE_RADII,
    MAX_WAKE_REFILL_RING_WIDTH_FRACTION, MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION,
    MAXIMUM_DECAY_ORBITS, MINOR_BODY_SHAPE_GENERATOR_VERSION, MINOR_BODY_SHAPE_TUNING,
    PHYSICAL_SCALE_TOLERANCE, RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION,
    RING_MOON_WAKE_PATCH_SLOTS, RING_MOON_WAKE_SHADER_SLOTS,
    WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII, WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII,
    WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION, WAKE_CROSS_TRACK_SUPPORT_WIDTHS,
    WAKE_DENSITY_ENVELOPE_RADII, WAKE_EXPANSION_RECOVERY_RADII,
    WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER, WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
    WAKE_FLOW_MAP_STRENGTH, WAKE_FLOW_RADIAL_PUSH_GAIN, WAKE_FLOW_RECOVERY_RADII,
    WAKE_FLOW_RESPONSE_FRACTION, WAKE_HEAD_SHOULDER_DENSITY_GAIN, WAKE_HEAD_SHOULDER_WIDTH_RADII,
    WAKE_LEADING_CLEARANCE_HILL_FRACTION, WAKE_MAP_INVERSE_ITERATIONS,
    WAKE_MAX_FLOW_EXPANSION_STRENGTH, WAKE_MAX_FLOW_SHEAR_STRENGTH, WAKE_MAX_SITE_DENSITY,
    WAKE_MIN_SPEED_RESPONSE_FACTOR, WAKE_MOON_CONTACT_ALONG_TRACK_RECOVERY_RADII,
    WAKE_MOON_CONTACT_CLEARANCE_FACTOR, WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII,
    WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS, WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS,
    WAKE_RECOVERY_START_FRACTION, WAKE_REFILL_TIME_ORBITS, WAKE_RESPONSE_ORBITS,
    WAKE_SHEAR_SIGMA_RECOVERY_FRACTION, WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION,
    WAKE_TEAR_TAPER_EXPONENT, WAKE_TEAR_TRAILING_SHOULDER_GAIN,
    WAKE_TRAILING_CLEARANCE_HILL_FRACTION, WAKE_WING_HALF_WIDTH_HILL_RADII,
    WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION, WAKE_WING_ROOT_WIDTH_FRACTION,
    WAKE_WING_SITE_DENSITY_GAIN, WAKE_WING_WIDTH_GROWTH_END_PROGRESS,
};
use super::{rejected, unknown_status};

pub(super) fn describe(In(_params): In<Option<Value>>) -> Result<Value, bevy::remote::BrpError> {
    let mut minor_moon_ring_wake_schema = json!({
        "diagnostics": "ring_presentation.minor_moon_wakes reports every minor-moon candidate for the ring host, including eligibility and shader-slot status, physical/presentation scale, ring-local center and interaction proxy, instantaneous signed relative-flow direction, relative inclination and fade weight, current signed plane height and normal speed, each node's radius/band eligibility/crossing time/direction, selected patch status and packed extents, current orbital radius, asymmetric leading/trailing clearance, Hill radius/extension, bounded wing geometry and support, relative velocity and speed response, refill time and spatial recovery length, packed flow and supplemental-site parameters, projected size estimates, and wake weight",
        "units": "scale factors, response/refill orbits, density probabilities, tuning fractions and weights are dimensionless; physical proxy, Hill, wing and recovery geometry use host radii; shader positions, axes and reach use display units; projected diameters are centered spherical estimates in physical pixels, not exact foreshortened ring-plane projections; relative/reference velocities are meters per second",
        "evaluation_model": "every moon candidate is evaluated each frame; the eight shader slots go to eligible wakes whose support is nearest the active camera-local close-particle field, while diagnostics retain all candidates. Eight is a per-frame rendering budget, not a limit on moons in the system",
        "per_ring_visible_wake_shader_slots": RING_MOON_WAKE_SHADER_SLOTS,
        "inclined_and_retrograde_cases": "one continuous field handles coplanar prograde, coplanar retrograde and inclined candidates. The 2D Step 5 field is unchanged at either coplanar limit; node patches add a bounded normal displacement for inclined passages",
        "physical_scale_tolerance": PHYSICAL_SCALE_TOLERANCE,
        "relative_flow_direction": "the along-track axis follows v_moon - v_ring and the trailing lobe extends opposite it; a tangential orbital-velocity fallback is used below the relative-flow deadband",
        "relative_flow_direction_deadband_speed_fraction": RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION,
        "speed_response": {
            "reference_speed": "local circular ring speed at the moon's current ring-plane radius",
            "factor": "minimum + (1 - minimum) / (1 + (relative_speed / reference_speed)^2)",
            "minimum_factor": WAKE_MIN_SPEED_RESPONSE_FACTOR,
            "scales": ["flow-map expansion and shear", "propeller-site gain", "head-shoulder site gain"],
            "contact_diversion": "not speed-scaled; the fitted-envelope no-go zone remains active"
        },
        "refill_time_orbits": WAKE_REFILL_TIME_ORBITS,
        "maximum_refill_ring_width_fraction": MAX_WAKE_REFILL_RING_WIDTH_FRACTION,
        "maximum_refill_flow_scale_radii": MAX_WAKE_REFILL_FLOW_SCALE_RADII,
        "orbital_radius_for_wake_geometry": "instantaneous ring-plane radius; used for Hill scale, local mean motion and Kepler-shear branches",
        "hill_extension_multiplier": HILL_EXTENSION_MULTIPLIER,
        "maximum_hill_extension_ring_width_fraction": MAX_HILL_EXTENSION_RING_WIDTH_FRACTION,
        "coplanar_2d_field": {
            "particle_response": "a stateless forward map applies monotone asymmetric-elliptical expansion, bounded along-track shear, then a fitted-envelope contact diversion to every deterministic base-site center. The contact flow pushes centers radially outward around the projected moon envelope, leaving an empty body-contact disk by transporting sites to its rim rather than deleting them. Each radial scalar inverse is fixed-iteration Newton; the contact disk itself has no preimage and maps its source search to the center. Grain coverage is evaluated around each displaced center, preserving grain silhouettes. Supplemental shoulder/Kepler-sheared sites recover only outside the expanded core. Fragment coordinates and alpha are not warped or masked",
            "density_envelope_radii": WAKE_DENSITY_ENVELOPE_RADII,
            "flow_map": {
                "strength": WAKE_FLOW_MAP_STRENGTH,
                "radial_push_gain": WAKE_FLOW_RADIAL_PUSH_GAIN,
                "longitudinal_push_gain": WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
                "response_fraction": WAKE_FLOW_RESPONSE_FRACTION,
                "expansion_strength_multiplier": WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER,
                "moon_contact_clearance_factor": WAKE_MOON_CONTACT_CLEARANCE_FACTOR,
                "moon_contact_cross_track_recovery_radii": WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII,
                "moon_contact_along_track_recovery_radii": WAKE_MOON_CONTACT_ALONG_TRACK_RECOVERY_RADII,
                "moon_contact_flow": "q = length(local_position / vec2(cross_recovery, along_recovery)); q becomes q + c_q(1 - q)^3 for q < 1 and is identity outside. Recovery radii are separate so along-track diversion can lengthen without widening. c_q follows the direction-dependent fitted-envelope radius and is capped at 0.30, keeping the radial derivative at least 0.1",
                "maximum_expansion_strength": WAKE_MAX_FLOW_EXPANSION_STRENGTH,
                "maximum_shear_strength": WAKE_MAX_FLOW_SHEAR_STRENGTH,
                "shear_sigma_recovery_fraction": WAKE_SHEAR_SIGMA_RECOVERY_FRACTION,
                "support_displacement_bound_flow_scale_fraction": WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION,
                "inverse_iterations_per_transform": WAKE_MAP_INVERSE_ITERATIONS,
                "recovery_radii": WAKE_FLOW_RECOVERY_RADII,
                "refill_time_orbits": WAKE_REFILL_TIME_ORBITS,
                "refill_length": "max(relative speed, local Hill-shear speed) times refill time; the existing flow recovery length is a floor, and the ring-width/flow-scale limits cap it whenever those limits permit",
                "expansion_recovery_radii": WAKE_EXPANSION_RECOVERY_RADII,
                "expansion_map": "r' = r + k r (1 - r/R)^3 inside R, identity outside; k is bounded to 3, keeping the radial derivative at least 0.25",
                "shear_map": "along-track displacement is a Gaussian-localized odd radial profile; its strength is capped so the shear derivative remains positive",
                "inverse": "undo contact diversion, then shear, then expansion, reversing wake-slot order; each scalar inverse uses fixed Newton iterations; destinations inside the empty contact disk use the central source estimate"
            },
            "base_site_probability": 1.0,
            "core_supplemental_site_recovery_radii": [
                WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII,
                WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII
            ],
            "head_shoulder_density_gain": WAKE_HEAD_SHOULDER_DENSITY_GAIN,
            "head_shoulder_width_radii": WAKE_HEAD_SHOULDER_WIDTH_RADII,
            "wing_site_density_gain": WAKE_WING_SITE_DENSITY_GAIN,
            "maximum_site_density_relative_to_baseline": WAKE_MAX_SITE_DENSITY,
            "response_orbits": WAKE_RESPONSE_ORBITS,
            "leading_clearance_hill_extension_fraction": WAKE_LEADING_CLEARANCE_HILL_FRACTION,
            "trailing_clearance_hill_extension_fraction": WAKE_TRAILING_CLEARANCE_HILL_FRACTION,
            "cross_track_clearance_hill_extension_fraction": WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION,
            "clearance_profile": {
                "longitudinal_taper_exponent": WAKE_TEAR_TAPER_EXPONENT,
                "trailing_shoulder_gain": WAKE_TEAR_TRAILING_SHOULDER_GAIN
            },
            "wing_shear": "exact local circular Kepler frequency difference integrated over response_orbits; inner and outer branches shear in opposite directions",
            "wing_radial_span_hill_radii_before_ring_band_and_length_caps": HILL_EXTENSION_MULTIPLIER,
            "wing_half_width_hill_radii": WAKE_WING_HALF_WIDTH_HILL_RADII,
            "wing_half_width_ring_width_fraction_cap": WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION,
            "maximum_wing_length_ring_width_fraction": MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION,
            "recovery_start_fraction": WAKE_RECOVERY_START_FRACTION,
            "cross_track_support_widths": WAKE_CROSS_TRACK_SUPPORT_WIDTHS,
            "wing_profile": {
                "root_half_width_fraction": WAKE_WING_ROOT_WIDTH_FRACTION,
                "width_growth_end_radial_progress": WAKE_WING_WIDTH_GROWTH_END_PROGRESS
            }
        },
        "high_motion_suppression": "diagnostic remains unevaluated; owner considers current behavior at high simulation rates acceptable and has deferred dedicated suppression work",
        "debug_views": {
            "keyboard_shortcut": "F8 cycles off -> flow -> jacobian -> inverse_residual -> off",
            "available_modes": ["off", "flow", "jacobian", "inverse_residual"],
            "mode_action": "game.action with action { type: set_ring_wake_debug_mode, mode: off|flow|jacobian|inverse_residual }",
            "flow": "direction hue and magnitude brightness visualize the forward site displacement sampled directly at each ring-local coordinate; red points along +X; the view is independent of the inverse search and appears only where displacement is materially nonzero",
            "jacobian": "central finite differences estimate det(I + grad(displacement)) directly at each ring-local coordinate, independent of the inverse search; cyan means local expansion and lower site density, orange means compression and higher site density, magenta means a folded map; neutral means near-baseline density",
            "inverse_residual": "shows the normalized residual after the same four damped Newton inverse steps used to center the fixed candidate search; green is low error, yellow is intermediate, and magenta is high error",
            "finite_difference_step": "1% of the nearby wake flow scale, holding the current close-detail weight fixed"
        }
    });
    let inclined_wake_schema = json!({
        "inclination_fade_sine_scale": INCLINATION_FADE_SINE,
        "minimum_inclination_weight_for_node_work": INCLINED_WAKE_TUNING.minimum_inclination_weight,
        "inclination_weight": "1 - exp(-(sin(relative_inclination) / inclination_fade_sine_scale)^2); exactly zero for both parallel and antiparallel orbit normals",
        "maximum_patch_decay_orbits": MAXIMUM_DECAY_ORBITS,
        "per_ring_crossing_patch_slots": RING_MOON_WAKE_PATCH_SLOTS,
        "node_crossing_model": "analytic roots of signed moon-orbit height in the active ring plane; node timing uses the orbit mean motion, including an authored override",
        "patch_mesh": "one shared fixed-topology grid per ring, at most two compacted patches per selected wake; the base annulus is masked beneath each patch and height/slope taper to zero at its perimeter",
        "patch_mesh_subdivisions": {
            "longitudinal": WAKE_PATCH_LONGITUDINAL_SUBDIVISIONS,
            "cross_track": WAKE_PATCH_CROSS_TRACK_SUBDIVISIONS
        },
        "patch_tuning": {
            "approach_refill_fraction": INCLINED_WAKE_TUNING.approach_refill_fraction,
            "approach_minimum_proxy_radii": INCLINED_WAKE_TUNING.approach_minimum_proxy_radii,
            "approach_ring_width_cap": INCLINED_WAKE_TUNING.approach_ring_width_cap,
            "downstream_refill_fraction": INCLINED_WAKE_TUNING.downstream_refill_fraction,
            "downstream_minimum_proxy_radii": INCLINED_WAKE_TUNING.downstream_minimum_proxy_radii,
            "downstream_ring_width_cap": INCLINED_WAKE_TUNING.downstream_ring_width_cap,
            "cross_track_clearance_multiplier": INCLINED_WAKE_TUNING.cross_track_clearance_multiplier,
            "cross_track_minimum_proxy_radii": INCLINED_WAKE_TUNING.cross_track_minimum_proxy_radii,
            "cross_track_ring_width_cap": INCLINED_WAKE_TUNING.cross_track_ring_width_cap,
            "maximum_height_hill_fraction": INCLINED_WAKE_TUNING.maximum_height_hill_fraction,
            "maximum_height_half_width_fraction": INCLINED_WAKE_TUNING.maximum_height_half_width_fraction,
            "maximum_height_ring_width_fraction": INCLINED_WAKE_TUNING.maximum_height_ring_width_fraction,
            "approach_time_factor": INCLINED_WAKE_TUNING.approach_time_factor,
            "maximum_decay_orbits": INCLINED_WAKE_TUNING.maximum_decay_orbits,
            "downstream_cutoff_decay_times": INCLINED_WAKE_TUNING.downstream_cutoff_decay_times,
            "wave_cycles": INCLINED_WAKE_TUNING.wave_cycles,
            "tail_decay_exponent": INCLINED_WAKE_TUNING.tail_decay_exponent,
            "minimum_patch_activity": INCLINED_WAKE_TUNING.minimum_patch_activity,
            "approach_fade_end_fraction": INCLINED_WAKE_TUNING.approach_fade_end_fraction,
            "downstream_fade_start_fraction": INCLINED_WAKE_TUNING.downstream_fade_start_fraction,
            "cross_track_fade_start_fraction": INCLINED_WAKE_TUNING.cross_track_fade_start_fraction,
            "tail_decay_gain": INCLINED_WAKE_TUNING.tail_decay_gain
        }
    });
    minor_moon_ring_wake_schema
        .as_object_mut()
        .expect("wake schema is an object")
        .insert("inclined_wake".to_owned(), inclined_wake_schema);
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "methods": {
            "game.describe": {"params": {}, "result": "This document"},
            "game.action": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "request_id": "unique client string, 1-128 bytes",
                    "action": "versioned typed game action"
                },
                "result": "queued command receipt"
            },
            "game.run_scenario": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "scenario_id": "unique scenario string",
                    "steps": [{"wait_frames_before": 0, "action": "typed game action"}]
                },
                "result": "queued command receipts, one per step"
            },
            "game.command_status": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "request_id": "one string",
                    "request_ids": "or an array of up to 128 strings"
                },
                "result": "queued, completed, rejected, or unknown"
            },
            "game.inspect": {
                "params": {"schema_version": ACTION_SCHEMA_VERSION},
                "result": "read-only scene, generation provenance, physical values, overrides, spin, orbit, minor-body shape and mesh-cache state, physical close-up frame and context IDs, ring profiles, and ring presentation clock"
            },
            "game.capture": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "file_name": "PNG file name saved under captures/"
                },
                "result": "screenshot capture scheduled"
            }
        },
        "actions": [
            "orbit_camera", "pan_camera", "zoom_camera", "focus_body",
            "regenerate_minor_body_appearance",
            "return_to_overview", "clear_selection", "cycle_scale_mode",
            "cycle_simulation_speed", "cycle_cloud_wind_speed_multiplier",
            "cycle_ring_wake_debug_mode", "set_ring_wake_debug_mode",
            "set_scale_mode", "pause_time", "resume_time", "set_simulation_time",
            "set_ambient_light", "set_body_mass", "set_body_radius",
            "set_star_luminosity", "set_body_spin", "set_body_orbit",
            "set_frame_orbit", "set_frame_pair_orbit", "regenerate_system"
        ],
        "keyboard_shortcuts": {
            "S": "cycle visual scale mode",
            "T": "cycle simulation speed: stopped, real time, 2x real time, 1/32 default, 1/16 default, 1/8 default, 1/4 default, half default, default",
            "W": "cycle gas giant cloud wind multiplier: 1, 1.25, 1.5, 2, 2.5, 3, 4, 6, 8, 10, 20, 50, 100, 250, 500, 1000",
            "F8": "cycle ring-wake diagnostics: off, displacement flow, site-map Jacobian",
            "J": "regenerate the focused minor body's seeded shape and surface appearance",
            "Space": "pause or resume without changing the selected speed"
        },
        "physical_units": {
            "mass_kg": "kilograms",
            "radius_m": "meters",
            "luminosity_w": "watts",
            "orbital_distances_m": "meters",
            "angles_rad": "radians",
            "clock.elapsed_seconds": "sandbox simulation seconds",
            "clock.time_scale": "simulated seconds per real second",
            "clock.ring_presentation.elapsed_seconds": "ring presentation-clock seconds derived from sandbox-time changes",
            "clock.ring_presentation.effective_rate_sim_seconds_per_real_second": "currently advancing ring presentation seconds per real second; zero when paused",
            "clock.ring_presentation.nominal_effective_rate_sim_seconds_per_real_second": "ring presentation rate after the smooth speed cap, before pause is applied",
            "clock.ring_presentation.rate_cap_sim_seconds_per_real_second and blend_end_time_scale_sim_seconds_per_real_second": "simulated seconds per real second",
            "clock.ring_presentation.presentation_multiplier": "dimensionless fraction of sandbox time used for ring material advection",
            "spin.angular_speed_rad_s": "signed radians per second",
            "spin.phase_at_epoch_rad": "radians at simulation time zero",
            "spin.pole_system": "unit vector in the system reference frame",
            "ring.inner_radius_m and ring.outer_radius_m": "meters from the host center",
            "ring_presentation.display_inner_radius and display_outer_radius": "current display-space radii from the host center",
            "ring_presentation.physical_reference_mean_motion_rad_s and physical_reference_orbital_period_seconds": "physical Keplerian angular rate and period at the geometric-mean ring radius",
            "ring_presentation.presentation_time_rate_sim_seconds_per_real_second": "effective ring presentation-clock rate after pause and speed mapping",
            "ring_presentation.visual_reference_phase_rate_rad_s": "physical reference mean motion multiplied by the effective ring presentation-clock rate",
            "ring_presentation.projected_width_px and projected_grain_size_px": "estimated screen-space radial and grain sizes in physical pixels",
            "ring_presentation.particle_detail_tier_size_px": "estimated projected particle diameters in physical pixels, ordered from coarsest to finest tier",
            "ring_presentation.particle_detail_tier_weights": "per-tier close-particle contribution at the nearest annulus patch, ordered from coarsest to finest; the weights sum to the local close-detail contribution",
            "ring_presentation.parent_particle_size_px and child_particle_size_px": "estimated projected diameter for the coarsest and first finer procedural particle tiers in physical pixels",
            "ring_presentation.parent_particle_weight and child_particle_weight": "dimensionless contributions from the coarsest and first finer detail tiers",
            "ring_presentation.procedural_particle_layer_active": "whether the seeded close-particle field has nonzero weight at the nearest annulus patch",
            "ring_presentation.view_plane_cosine": "absolute cosine between the camera direction and ring plane normal; 1 is face-on and 0 is edge-on",
            "ring_presentation.stellar_plane_incidence": "irradiance-weighted absolute cosine between stellar directions and the ring plane normal",
            "ring_presentation.shadow_source_count": "number of stellar sources used by analytic ring shadows and ringshine",
            "ring_presentation.ringshine_gain": "presentation-scaled ringshine gain before sector, optical-depth, shadow, and surface-angle terms",
            "ring.material_density_kg_m3": "kilograms per cubic meter",
            "ring.normal_optical_depth": "dimensionless normal optical depth",
            "ring.reference_mean_motion_rad_s": "radians per second, derived from host mass and ring radius"
        },
        "minor_moon_schema": {
            "body_kind": "minor-moon",
            "body_field": "bodies[].minor_body_shape",
            "adaptive_focused_visual_radius_factor": ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR,
            "adaptive_focused_visual_radius_scope": "one-third of the previous mapped radius when the host planet is focused in Adaptive mode; changes rendered/pick radius only, not physical radius or orbit positions",
            "adaptive_ring_host_minor_moon_orbit_mapping": "ring-host minor-moon centers and orbit paths use their physical host-relative radius multiplied by host display radius / host physical radius, matching the rendered ring radii; this mapping blends to the shared linear physical scale with camera proximity",
            "shape_descriptor": "generator_version plus deterministic u64 seed; drives a cached seeded mesh with triaxial, bilobate, impact-sculpted, faceted, or equatorial-ridge morphology",
            "shape_presentation": "bodies[].minor_body_shape_presentation reports deterministic morphology, shader surface kind, local axis scales and its dominant feature axis, the spin-invariant interaction envelope semiaxes in body radii, the proxy's attached mesh asset, cached LOD match and vertex bounds, mesh generator version, four available LOD levels, cache state, and whether this body owns the active close-up frame",
            "regenerate_appearance": "game.action with type regenerate_minor_body_appearance and body_id; only accepted while that minor body is fully focused. Advances its deterministic shape seed and rebuilds its mesh and rocky surface appearance without changing physical or orbital state",
            "shape_tuning": {
                "supported_versions": [MINOR_BODY_SHAPE_GENERATOR_VERSION],
                "morphology_families": ["triaxial", "bilobate", "impact-sculpted", "faceted", "equatorial-ridge"],
                "family_weights": MINOR_BODY_SHAPE_TUNING.family_weights,
                "axis_scale_range": MINOR_BODY_SHAPE_TUNING.axis_scale_range,
                "noise_frequencies": MINOR_BODY_SHAPE_TUNING.noise_frequencies,
                "noise_amplitudes": MINOR_BODY_SHAPE_TUNING.noise_amplitudes,
                "radial_bounds": MINOR_BODY_SHAPE_TUNING.radial_bounds,
                "lobe_strength_range": MINOR_BODY_SHAPE_TUNING.lobe_strength_range,
                "dent_depth_range": MINOR_BODY_SHAPE_TUNING.dent_depth_range,
                "dent_angular_radius_rad_range": MINOR_BODY_SHAPE_TUNING.dent_angular_radius_rad_range,
                "ridge_height_range": MINOR_BODY_SHAPE_TUNING.ridge_height_range,
                "ridge_width_rad_range": MINOR_BODY_SHAPE_TUNING.ridge_width_rad_range,
                "facet_plane_count": MINOR_BODY_SHAPE_TUNING.facet_plane_count,
                "facet_plane_offset_range": MINOR_BODY_SHAPE_TUNING.facet_plane_offset_range
            },
            "closeup_frame": "game.inspect.minor_body_closeup; focus switches to physical scale, rebases display coordinates around the selected body using DVec3 subtraction before f32 conversion, and keeps the host, direct satellite siblings, and system stars as context; automatic return threshold is reported in display units",
            "mesh_cache": "bounded to 128 shape descriptors; four cached LODs per descriptor, with the highest level capped at 5,120 triangles",
            "is_ring_crossing_specimen": "true for the reserved inclined minor-moon ID slot that passes through the ring plane",
            "is_ring_embedded_specimen": "true for the reserved circular minor-moon ID slot embedded in the ring plane",
            "is_ring_fast_encounter_specimen": "true for the reserved coplanar eccentric minor moon, initialized at periapsis inside the ring annulus",
            "is_ring_retrograde_specimen": "true for the reserved circular minor moon orbiting opposite the host spin in the ring annulus"
        },
        "minor_moon_ring_wake_schema": minor_moon_ring_wake_schema,
        "minor_moon_generation_settings": {
            "count_per_planet": "minor_moons.count_per_planet; independent uniform integer range per eligible rocky planet or gas giant; default 0..=2",
            "radius_m": "minor_moons.radius_m; logarithmically sampled physical radius, default 3,000..30,000 m",
            "density_kg_m3": "minor_moons.density_kg_m3; sampled bulk density used to derive each body's Kepler mass, default 800..3,500 kg/m^3; population counts do not use a mass budget",
            "cold_eccentricity": "minor_moons.cold_eccentricity; common low-e range, default 0..=0.04",
            "high_eccentricity_probability": "minor_moons.high_eccentricity_probability; independent per-body chance, default 0.05",
            "high_eccentricity": "minor_moons.high_eccentricity; separate hot-orbit range, default 0.25..=0.70",
            "orbital_plane_tilt_std_dev_rad": "Rayleigh spread around the host spin equator, which defines its ring plane; default 2.5 degrees",
            "spin_period_s": "minor_moons.spin_period_s; logarithmically sampled spin-period range, default 7,200..86,400 s",
            "force_ring_crossing_specimen": "when true, adds one reserved-ID minor moon to the innermost gas giant with generated rings; generation errors if no such ring host exists",
            "force_ring_embedded_specimen": "when true, adds one reserved-ID circular minor moon inside the innermost gas giant's ring annulus, exactly aligned with the host spin pole; generation errors if no such ring host exists",
            "force_ring_fast_encounter_specimen": "when true, adds one reserved-ID, coplanar eccentric minor moon with periapsis in the ring annulus and initial phase at periapsis; generation errors if a sufficiently fast stable orbit is unavailable",
            "force_ring_retrograde_specimen": "when true, adds one reserved-ID circular minor moon opposite the host spin near the outer ring annulus; generation errors if no stable orbit is available",
            "ring_crossing_inclination_rad": "minimum tilt from the host equator for that fixture; default 5 degrees"
        },
        "body_presentation_schema": {
            "bodies[].parent_shadow_enabled": "whether finite-star occultation by a rocky-planet or gas-giant parent is applied to this moon"
        },
        "ring_generation_schema": {
            "body_field": "bodies[].ring_generation",
            "null_for": "stars, rocky planets, and moons",
            "statuses": {
                "no_occurrence": "occurrence_probability and occurrence_draw; the draw did not pass the occurrence check",
                "no_stable_region": "occurrence provenance, sampled material and density, Roche/Hill radii, stable outer bound, and rejected radial interval",
                "generated": "occurrence provenance, forced flag, and profile"
            },
            "material_values": ["water_ice", "silicate_rock", "dusty_mix"],
            "profile_fields": {
                "seed": "u64 shader/profile seed",
                "version": "ring profile generator version",
                "inner_radius_m": "inner edge from the host center, meters",
                "outer_radius_m": "outer edge from the host center, meters",
                "roche_radius_m": "fluid Roche estimate for the host and material density, meters",
                "hill_radius_m": "Hill estimate using host pericenter and total stellar mass, meters",
                "stable_outer_bound_m": "conservative stable fraction of Hill radius, meters",
                "material": "bounded material family",
                "material_density_kg_m3": "sampled material density, kilograms per cubic meter",
                "color_srgb": "bounded RGB triplet",
                "normal_optical_depth": "dimensionless normal optical depth",
                "roughness": "dimensionless visual material control",
                "grain_scale_radial_fraction": "visual grain scale as a fraction of ring width",
                "clump_strength": "dimensionless visual clump control",
                "facet_slope_rad": "virtual facet slope in ring-local space; no geometric thickness",
                "gaps": "radial intervals with inner_fraction, outer_fraction, and residual_optical_depth",
                "phase_at_epoch_rad": "seeded phase in radians at simulation time zero",
                "reference_mean_motion_rad_s": "Keplerian angular speed at the geometric-mean ring radius"
            }
        },
        "ring_generation_settings": {
            "ring_system_probability": "overrides.ring_system_probability; finite value in 0..=1, default 0.35 per gas giant",
            "force_innermost_gas_giant_ring": "overrides.force_innermost_gas_giant_ring; boolean, default false; forces the smallest-semimajor-axis gas giant and errors if no stable profile can be generated"
        },
        "ring_presentation_schema": {
            "body_field": "bodies[].ring_presentation; null when no ring proxy exists",
            "lod_weights": {
                "distant": "filtered annulus contribution",
                "intermediate": "band-clumping contribution",
                "close": "local procedural-particle contribution at the nearest ring patch; the rest of the annulus remains on its current representation"
            },
            "close_detail_weight_at_nearest_ring_patch": "local near-field blend weight at the point on the annulus nearest the camera",
            "close_particle_size_px": "estimated procedural particle diameter in physical pixels at the nearest ring patch",
            "close_particle_tuning": {
                "site_spacing_scale": 0.42,
                "particle_diameter_scale": 0.90,
                "tier_split_start_diameters": [200.0, 100.0, 80.0, 60.0],
                "tier_split_full_diameters": [120.0, 60.0, 48.0, 36.0],
                "tier_split_threshold_units": "Each value is measured in the current coarser tier's particle diameters, ordered from coarsest split to finest split.",
                "gap_center_site_occupancy_floor": 0.025,
                "gap_particle_visibility_floor": 0.30,
                "gap_density_response_power": 2.0,
                "gap_edge_filter_max_fraction_of_width": 0.125,
                "proximity_fade_host_radii": [0.45, 2.25],
                "proximity_fade_basis": "local Euclidean camera-to-ring-fragment distance; representation LOD does not depend on camera angle or projected particle size",
                "differential_shear_filter_cells_per_pixel": [0.35, 0.9],
                "description": "The flat annulus shades a seeded jittered Cartesian particle field directly in its fragment shader. Cells have a deterministic count of zero, one, or two sites (mean 1.5), with widened independent jitter; a bounded 5x5 cell neighborhood finds the nearest site. The generated grain scale and 0.42 spacing factor set the coarsest tier; each of four finer tiers uses 0.202 of its predecessor's spacing. Each fragment selects and crossfades at most two adjacent tiers by camera-to-fragment distance measured in the active tier's particle diameters, so fine detail stays local to the close camera patch. Every tier uses the same gap occupancy and particle coverage law; coverage and gap attenuation are crossfaded together to preserve expected apparent density. Authored gap optical depth controls stochastic site occupancy, with a 2.5% floor; accepted gap grains retain 30% minimum visibility. Local Euclidean camera-to-fragment distance controls the annulus handoff from 2.25 to 0.45 host radii. A linear annulus residual and linearly progressing, cell-seeded activation keep both representations visible through more of the transition. Material coordinates advect with local Keplerian differential rotation; screen derivatives antialias particle contours but do not select particle LOD. Unresolved shear falls back to rigid reference-radius rotation when it crosses 0.35-0.9 particle cells per screen pixel. The layer allocates no per-particle mesh, vertices, entities, or draw calls."
            },
            "close_patch_distance_display": "camera-to-nearest-annulus distance in display units",
            "close_layer_scope": "selection-independent. The flat annulus shades seeded particles in its fragment shader, with no particle mesh or draw batch. Local Euclidean camera-to-fragment distance drives the 2.25-to-0.45-host-radius annulus handoff, while local distance in active-tier particle diameters selects among five detail levels. Each adjacent-tier transition crossfades two independently seeded fields with matched mean coverage and gap attenuation; only the camera-local patch resolves into the finer tiers. Camera angle and projected size do not select representation. Jittered Cartesian cells contain zero, one, or two deterministic sites, with a 5x5 neighborhood query and wider cell-local jitter. Their spacing follows the generated grain scale, reducing by 0.202 at each finer tier. The material field advects on local Keplerian orbits. Unresolved differential shear is filtered toward rigid reference-radius rotation when it exceeds the projected particle-cell scale. Gap occupancy stays sparse, and accepted grains are attenuated by a visibility floor without applying the annulus's zero-opacity gap mask. Particle contour antialiasing uses screen derivatives. The annulus fades only where the local particle field replaces it, then returns as that field fades; the rest of the same ring remains smooth.",
            "view_plane_cosine": "absolute camera/ring-plane cosine for interpreting edge-on captures",
            "stellar_plane_incidence": "irradiance-weighted light/ring-plane cosine; controls the ringshine incident-light approximation",
            "shadow_source_count": "active generated stellar sources evaluated by the analytic ring-shadow approximation",
            "ringshine_gain": "presentation-scaled ringshine gain; final per-pixel light also depends on visible ring sectors, optical depth, shadows, surface latitude, and terminator angle",
            "ring_presentation.differential_phase_span_rad": "unwrapped Keplerian phase difference across the ring width before screen-space filtering",
            "ring_presentation.differential_shear_cells_per_pixel": "estimated material-coordinate shear in parent-cell widths per screen pixel",
            "ring_presentation.phase_table_quality": "weight that suppresses differential motion when radial phase samples approach aliasing",
            "ring_presentation.screen_motion_visibility": "screen-space weight for resolving differential shear in the close particle field",
            "ring_presentation.differential_motion_weight and motion_detail_visibility": "combined weight applied to differential particle advection; zero retains rigid reference-radius rotation",
            "phase_at_inner_rad, phase_at_middle_rad, phase_at_outer_rad": "wrapped physical phases evaluated at representative radii using ring presentation time"
        },
        "ring_presentation_clock_schema": {
            "elapsed_seconds": "deterministic ring time advanced from sandbox-time deltas; pause freezes it and time changes adjust its rate without a phase jump",
            "presentation_multiplier": "one at real-time simulation; smoothly declines through the configured blend range toward the effective-rate cap as simulation accelerates",
            "rate_cap_sim_seconds_per_real_second": "initially 648; effective ring-time rate is capped at this value after the 10x blend endpoint"
        },
        "regenerate_system": {
            "seed": "u64; deterministic with the same normalized config and generator version",
            "config": "GenerationConfig with profile_weights, optional physical overrides, ring settings, gas_giant_appearance controls, and a separate minor_moons settings object"
        },
        "set_frame_pair_orbit": {
            "frame_id": "orbital frame whose two direct members form a barycentric pair",
            "orbit": "relative Kepler orbit of the pair; child barycentric orbits are derived from their masses"
        },
        "set_frame_orbit": {
            "frame_id": "nested frame whose barycenter has a parent frame",
            "orbit": "orbit of this frame's barycenter around its parent frame's barycenter; root frames have no such orbit"
        }
    }))
}

pub(super) fn run_scenario(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let scenario: ScenarioRequest = match serde_json::from_value(params) {
        Ok(scenario) => scenario,
        Err(error) => return Ok(rejected(&format!("invalid scenario: {error}"))),
    };
    match queue.submit_scenario(scenario) {
        Ok(steps) => Ok(json!({
            "schema_version": ACTION_SCHEMA_VERSION,
            "status": "queued",
            "steps": steps
        })),
        Err(error) => Ok(rejected(&error)),
    }
}

pub(super) fn submit_action(
    In(params): In<Option<Value>>,
    mut queue: bevy::prelude::ResMut<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: ActionRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid action request: {error}"))),
    };
    match queue.submit(request) {
        Ok(result) => Ok(serde_json::to_value(result).expect("action result is JSON-safe")),
        Err(error) => Ok(rejected(&error)),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusRequest {
    schema_version: u32,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    request_ids: Vec<String>,
}

pub(super) fn command_status(
    In(params): In<Option<Value>>,
    queue: bevy::prelude::Res<ActionQueue>,
) -> Result<Value, bevy::remote::BrpError> {
    let Some(params) = params else {
        return Ok(rejected("params object is required"));
    };
    let request: StatusRequest = match serde_json::from_value(params) {
        Ok(request) => request,
        Err(error) => return Ok(rejected(&format!("invalid status request: {error}"))),
    };
    if request.schema_version != ACTION_SCHEMA_VERSION {
        return Ok(rejected(&format!(
            "unsupported schema_version {}; expected {ACTION_SCHEMA_VERSION}",
            request.schema_version
        )));
    }
    if let Some(request_id) = request.request_id {
        return Ok(queue.status(&request_id).map_or_else(
            || unknown_status(&request_id),
            |result| serde_json::to_value(result).expect("action result is JSON-safe"),
        ));
    }
    if request.request_ids.is_empty() || request.request_ids.len() > 128 {
        return Ok(rejected(
            "provide request_id or request_ids containing 1 to 128 ids",
        ));
    }
    Ok(json!({
        "schema_version": ACTION_SCHEMA_VERSION,
        "results": request.request_ids.iter().map(|request_id| {
            queue.status(request_id).map_or_else(
                || unknown_status(request_id),
                |result| serde_json::to_value(result).expect("action result is JSON-safe"),
            )
        }).collect::<Vec<_>>()
    }))
}
