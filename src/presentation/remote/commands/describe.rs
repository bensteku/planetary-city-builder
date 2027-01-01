use bevy::ecs::system::In;
use serde_json::{Value, json};

use super::super::super::actions::ACTION_SCHEMA_VERSION;
use super::super::{MAX_GLOBAL_CATALOG_QUERY_COUNT, MAX_MARKER_QUERY_COUNT};
use crate::universe::{DEFAULT_GLOBAL_SYSTEM_COUNT, MAX_GLOBAL_SYSTEM_COUNT};
mod presentation_schema;
use super::super::super::scene::{
    ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR, COPLANAR_ORBIT_TOLERANCE_RAD,
    FULL_MARKER_BODY_DIAMETER_PX, FULL_MARKER_PIXEL_FLUX, HILL_EXTENSION_MULTIPLIER,
    MAX_HILL_EXTENSION_RING_WIDTH_FRACTION, MAX_UNRESOLVED_BODY_DIAMETER_PX,
    MAX_WAKE_REFILL_FLOW_SCALE_RADII, MAX_WAKE_REFILL_RING_WIDTH_FRACTION,
    MAX_WAKE_WING_LENGTH_RING_WIDTH_FRACTION, MIN_MARKER_PIXEL_FLUX,
    MINOR_BODY_SHAPE_GENERATOR_VERSION, MINOR_BODY_SHAPE_TUNING, PHYSICAL_SCALE_TOLERANCE,
    RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION, RING_MOON_WAKE_SHADER_SLOTS,
    UNRESOLVED_MARKER_DIAMETER_PX, WAKE_CORE_SITE_ADDITION_RECOVERY_END_RADII,
    WAKE_CORE_SITE_ADDITION_RECOVERY_START_RADII, WAKE_CROSS_TRACK_CLEARANCE_HILL_FRACTION,
    WAKE_CROSS_TRACK_SUPPORT_WIDTHS, WAKE_DENSITY_ENVELOPE_RADII, WAKE_EXPANSION_RECOVERY_RADII,
    WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER, WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
    WAKE_FLOW_MAP_STRENGTH, WAKE_FLOW_RADIAL_PUSH_GAIN, WAKE_FLOW_RECOVERY_RADII,
    WAKE_FLOW_RESPONSE_FRACTION, WAKE_HEAD_SHOULDER_DENSITY_GAIN, WAKE_HEAD_SHOULDER_WIDTH_RADII,
    WAKE_LEADING_CLEARANCE_HILL_FRACTION, WAKE_MAP_INVERSE_ITERATIONS,
    WAKE_MAX_FLOW_EXPANSION_STRENGTH, WAKE_MAX_FLOW_SHEAR_STRENGTH, WAKE_MAX_SITE_DENSITY,
    WAKE_MIN_SPEED_RESPONSE_FACTOR, WAKE_MOON_CONTACT_CLEARANCE_FACTOR,
    WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII, WAKE_MOON_CONTACT_LEADING_RECOVERY_RADII,
    WAKE_MOON_CONTACT_TRAILING_RECOVERY_RADII, WAKE_RECOVERY_START_FRACTION,
    WAKE_REFILL_TIME_ORBITS, WAKE_RESPONSE_ORBITS, WAKE_SHEAR_SIGMA_RECOVERY_FRACTION,
    WAKE_SUPPORT_DISPLACEMENT_BOUND_FLOW_SCALE_FRACTION, WAKE_TEAR_TAPER_EXPONENT,
    WAKE_TEAR_TRAILING_SHOULDER_GAIN, WAKE_TRAILING_CLEARANCE_HILL_FRACTION,
    WAKE_WING_HALF_WIDTH_HILL_RADII, WAKE_WING_HALF_WIDTH_RING_WIDTH_FRACTION,
    WAKE_WING_ROOT_WIDTH_FRACTION, WAKE_WING_SITE_DENSITY_GAIN,
    WAKE_WING_WIDTH_GROWTH_END_PROGRESS,
};

pub(in crate::presentation::remote) fn describe(
    In(_params): In<Option<Value>>,
) -> Result<Value, bevy::remote::BrpError> {
    let ring_wake_flow_map = json!({
        "strength": WAKE_FLOW_MAP_STRENGTH,
        "radial_push_gain": WAKE_FLOW_RADIAL_PUSH_GAIN,
        "longitudinal_push_gain": WAKE_FLOW_LONGITUDINAL_PUSH_GAIN,
        "response_fraction": WAKE_FLOW_RESPONSE_FRACTION,
        "expansion_strength_multiplier": WAKE_FLOW_EXPANSION_STRENGTH_MULTIPLIER,
        "moon_contact_clearance_factor": WAKE_MOON_CONTACT_CLEARANCE_FACTOR,
        "moon_contact_section": "the fitted spin-invariant ellipsoid is sliced by ring-local z = 0. Its parallel/perpendicular semiaxes and shifted in-plane center are packed in the contact-section uniform. The existing clearance factor inflates the section before the bounded planar diversion; zero-height slices reproduce the accepted embedded-moon footprint",
        "moon_contact_recovery_radii_cross_leading_trailing": [
            WAKE_MOON_CONTACT_CROSS_TRACK_RECOVERY_RADII,
            WAKE_MOON_CONTACT_LEADING_RECOVERY_RADII,
            WAKE_MOON_CONTACT_TRAILING_RECOVERY_RADII
        ],
        "moon_contact_flow": "q = length(local_position / vec2(cross_recovery, side_recovery)); q becomes q + c_q(1 - q)^3 for q < 1 and is identity outside. Leading/trailing recovery radii are separate and follow signed wake motion; the direction-only ellipse preserves the scalar inverse. c_q follows the direction-dependent fitted-envelope radius and is capped at 0.30, keeping the radial derivative at least 0.1",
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
    });
    let ring_wake_speed_response = json!({
        "reference_speed": "local circular ring speed at the moon's current ring-plane radius",
        "factor": "minimum + (1 - minimum) / (1 + (relative_speed / reference_speed)^2)",
        "minimum_factor": WAKE_MIN_SPEED_RESPONSE_FACTOR,
        "scales": ["flow-map expansion and shear", "propeller-site gain", "head-shoulder site gain"],
        "contact_diversion": "not speed-scaled; the fitted-envelope no-go zone remains active"
    });
    let coplanar_2d_field = json!({
        "particle_response": "a stateless forward map applies monotone asymmetric-elliptical expansion, bounded along-track shear, then a fitted-envelope contact diversion to every deterministic base-site center. Contact recovery is shortest ahead of the moon and extends farther behind it along the signed wake-motion axis, while cross-track width and near-body clearance stay fixed. The contact flow pushes centers radially outward around the projected moon envelope, leaving an empty body-contact disk by transporting sites to its rim rather than deleting them. Each radial scalar inverse is fixed-iteration Newton; the contact disk itself has no preimage and maps its source search to the center. Grain coverage is evaluated around each displaced center, preserving grain silhouettes. Supplemental shoulder/Kepler-sheared sites recover only outside the expanded core. Fragment coordinates and alpha are not warped or masked",
        "density_envelope_radii": WAKE_DENSITY_ENVELOPE_RADII,
        "flow_map": ring_wake_flow_map,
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
    });
    let minor_moon_ring_wake_schema = json!({
        "diagnostics": "ring_presentation.minor_moon_wakes reports every minor-moon candidate for the ring host, including eligibility and 2D shader-slot status, physical/presentation scale and scale-match fade weight, ring-local center and interaction proxy, current ring-plane distance and normal velocity, ring-plane proximity weight, effective orbit inclination, exact fitted-ellipsoid ring-plane contact section, ascending and descending node radii/positions/relative velocities and adjacent crossing times, node/ring radial-band intersection, existing wake geometry and packed 2D shader values",
        "units": "scale factors, response/refill orbits, weights and tuning fractions are dimensionless; angles use radians; node times use sandbox seconds; plane distance, node positions, support and radial geometry use host radii; contact-section positions and axes use physical meters; relative/reference velocities are meters per second; shader positions, axes and reach use display units; projected diameters are centered spherical estimates in physical pixels, not exact foreshortened ring-plane projections",
        "evaluation_model": "every moon candidate is evaluated each frame; the eight shader slots go to eligible wakes whose support is nearest the active camera-local close-particle field, while diagnostics retain all candidates. Eight is a per-frame rendering budget, not a limit on moons in the system",
        "per_ring_visible_wake_shader_slots": RING_MOON_WAKE_SHADER_SLOTS,
        "inclined_and_retrograde_cases": "coplanar retrograde and inclined crossings use the existing 2D annulus particle map. Inclined wake strength fades smoothly with the moon's current distance from the ring plane; the exact fitted-ellipsoid contact section supplies the opening while the existing expansion and shear map moves grains around it",
        "inclined_crossing_2d_model": {
            "rendering": "2D annulus shader only; no elevated particle instances or ring geometry changes",
            "eligibility": "at least one analytic ascending or descending node must fall within the dense ring's radial band",
            "plane_distance_weight": "full while the fitted proxy intersects the ring plane, then smoothstep-fades to zero at the existing finite wake-support radius",
            "passage_opening": "the fitted ellipsoid's exact ring-plane section supplies the contact clearance",
            "particle_flow": "the existing asymmetric expansion and along-track shear map remains active for crossing moons and is weighted by plane distance, camera proximity and relative-speed response",
            "recovery": "as the moon moves away from the plane, the 2D map fades smoothly and the opening refills"
        },
        "physical_scale_tolerance": PHYSICAL_SCALE_TOLERANCE,
        "physical_scale_fade": "wake weight smoothstep-fades from full strength at exact physical scale to zero at physical_scale_tolerance relative deviation",
        "coplanar_orbit_tolerance_rad": COPLANAR_ORBIT_TOLERANCE_RAD,
        "relative_flow_direction": "the along-track axis follows v_moon - v_ring and the trailing lobe extends opposite it; a tangential orbital-velocity fallback is used below the relative-flow deadband",
        "relative_flow_direction_deadband_speed_fraction": RELATIVE_FLOW_DIRECTION_DEADBAND_SPEED_FRACTION,
        "speed_response": ring_wake_speed_response,
        "refill_time_orbits": WAKE_REFILL_TIME_ORBITS,
        "maximum_refill_ring_width_fraction": MAX_WAKE_REFILL_RING_WIDTH_FRACTION,
        "maximum_refill_flow_scale_radii": MAX_WAKE_REFILL_FLOW_SCALE_RADII,
        "orbital_radius_for_wake_geometry": "instantaneous ring-plane radius; used for Hill scale, local mean motion and Kepler-shear branches",
        "hill_extension_multiplier": HILL_EXTENSION_MULTIPLIER,
        "maximum_hill_extension_ring_width_fraction": MAX_HILL_EXTENSION_RING_WIDTH_FRACTION,
        "coplanar_2d_field": coplanar_2d_field,
        "high_motion_suppression": "diagnostic remains unevaluated; owner considers current behavior at high simulation rates acceptable and has deferred dedicated suppression work",
    });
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
                "result": "read-only scene and camera/navigation state, including active system identity, settled presentation view and interstellar transition phase, target/source, normalized progress, driver and tuning; dynamic overview maximum zoom distance and whether overview is at that limit; UI-overlay mode and visibility, potential-habitability summaries; per-body unresolved reflected-light marker estimates; generation provenance; physical values, overrides, spin, orbit, accretion-disk source/radii/power, minor-body shape and mesh-cache state; minor-body close-up context and shared render origin; ring profiles; and ring presentation clock"
            },
            "game.universe": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "catalog_start": "optional stable-ID-sorted catalog offset, defaults to 0",
                    "catalog_count": format!("optional number of system summaries, defaults to 32 and is bounded to 1 through {MAX_GLOBAL_CATALOG_QUERY_COUNT}")
                },
                "result": format!("read-only world seed/settings, default development population {DEFAULT_GLOBAL_SYSTEM_COUNT}, hard maximum system count {MAX_GLOBAL_SYSTEM_COUNT}, aggregate record/work estimates and budgets, Earth-relative playable-region placement, starfield provenance, active stable SystemId, and a bounded catalog page with each system's global localization and system-local body/frame identities and counts")
            },
            "game.markers": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "marker_start": "optional stable-SystemId-sorted marker offset, defaults to 0",
                    "marker_count": format!("optional number of marker derivations, defaults to 32 and is bounded to 1 through {MAX_MARKER_QUERY_COUNT}"),
                    "measure_pick_at_view_center": "optional boolean, defaults to false; measures one read-only hit test through the current interstellar camera at viewport center"
                },
                "result": "read-only presentation view, selected and locked system identity/source, transition phase/progress/tuning, current interstellar camera pose, and a bounded page of generated marker placements and center appearance/composition derivation; optionally includes a center-pick timing sample"
            },
            "game.habitability": {
                "params": {
                    "schema_version": ACTION_SCHEMA_VERSION,
                    "family_id": "serialized OrbitalFamilyId for one circumstellar or circumbarycentric family",
                    "cell_start": "optional row-major cell offset, defaults to 0",
                    "cell_count": "required number of cells to return, from 1 through max_cell_count"
                },
                "max_cell_count": super::super::MAX_HABITABILITY_QUERY_CELLS,
                "result": "one bounded family-grid slice with physical plane offsets, mean bolometric flux in Earth-equivalent units, independent stability and flux classifications, grid geometry and generation freshness"
            },
            "game.performance": {
                "params": {"schema_version": ACTION_SCHEMA_VERSION},
                "result": "read-only frame count and a bounded history of recent frame times in milliseconds"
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
            "orbit_camera", "pan_camera", "zoom_camera", "focus_body", "look_at_body",
            "cycle_major_body_look_target",
            "regenerate_minor_body_appearance",
            "return_to_overview", "clear_selection", "toggle_ui_overlays", "toggle_habitability_overlay", "cycle_scale_mode",
            "cycle_simulation_speed", "cycle_cloud_wind_speed_multiplier",
            "set_scale_mode", "set_view_mode", "select_system", "clear_system_selection",
            "pause_time", "resume_time", "set_simulation_time",
            "set_ambient_light", "set_body_mass", "set_body_radius",
            "set_star_luminosity", "set_body_spin", "set_body_orbit",
            "set_frame_orbit", "set_frame_pair_orbit", "regenerate_system",
            "rebuild_global_universe"
        ],
        "keyboard_shortcuts": {
            "Escape": "in overview, clear the selection; outside overview, return to overview",
            "S": "cycle active visual scale mode: adaptive -> presentation -> physical -> adaptive; while focused on a minor moon, apply the mode immediately and smoothly retarget the camera",
            "U": "cycle selection and orbit indicators through all, without minor-moon orbits, and hidden; starts without minor-moon orbits",
            "H": "toggle the potential-habitability overlay independently of U and camera focus; visible while its screen data is current",
            "I": "aim the camera at the next star or major planet ordered by orbit extent, wrapping to the first; minor moons are skipped",
            "T": "cycle simulation speed: 1, 3, 60, 3600, 21600, 43200, 86400, 604800 simulated seconds per real second; does not resume a paused clock",
            "J": "when a minor moon is fully focused, replace its procedural shape and surface appearance with a new seeded variant",
            "R": "generate a new complete system from the default generation config and an operating-system-random seed; replaces the current system and returns the camera to overview",
            "G": "rebuild the global universe from an operating-system-random world seed and the currently installed global settings; replaces the active system and starfield data",
            "M": "animate between system and interstellar views; entering system targets the locked or manually selected system, then the nearest projected marker; pressing M during travel reverses direction and simulation time is preserved",
            "Space": "pause or resume the simulation without changing the selected speed"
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
        "habitability_screen": {
            "algorithm_version": crate::universe::HABITABILITY_SCREEN_ALGORITHM_VERSION,
            "classification": "potential habitability requires both the stable circular reference radius and inclusive mean bolometric flux interval; it is not a climate or life guarantee",
            "mean_flux_units": "Earth-equivalent bolometric flux",
            "grid_offsets": "two-dimensional physical meters in the family plane, row-major from the negative edge",
            "cells_per_side_default": crate::universe::HabitabilityScreenSettings::default().cells_per_side,
            "cells_per_side_max": crate::universe::MAX_HABITABILITY_CELLS_PER_SIDE,
            "heatmap": "Green cells pass both orbital stability and flux checks, with saturation and opacity strongest near the flux-band midpoint; yellow cells pass stability only and fade with log1p flux distance to the band; red cells pass flux only and fade with physical distance to the stable annulus; cells failing both or suppressed by a circumstellar sweep are transparent",
            "circumstellar_sweep": {
                "rule": "barycentric cells within any viable circumstellar family's swept maximum apoapsis envelope are suppressed; cells outside those envelopes retain their barycentric flux classification",
                "margin_fraction": crate::universe::CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION,
                "phase_samples_per_independent_orbit": crate::universe::CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT
            },
            "query_method": "game.habitability",
            "maximum_cells_per_query": super::super::MAX_HABITABILITY_QUERY_CELLS
        },
        "minor_moon_schema": {
            "body_kind": "minor-moon",
            "body_field": "bodies[].minor_body_shape",
            "physical_orbit_attributes": "bodies[].minor_moon_properties reports material, regular/irregular/ring-plane class and synchronous-spin status; bulk density, mass, radius, orbit and spin are separate authoritative records",
            "adaptive_focused_visual_radius_factor": ADAPTIVE_FOCUSED_MINOR_MOON_RADIUS_FACTOR,
            "adaptive_focused_visual_radius_scope": "one-third of the previous mapped radius when the host planet is focused in Adaptive mode; changes rendered/pick radius only, not physical radius or orbit positions",
            "presentation_radius_mapping": "physical radius in meters / METERS_PER_DISPLAY_UNIT × MINOR_MOON_PRESENTATION_RADIUS_MULTIPLIER; the multiplier is dimensionless and preserves minor-moon size ordering while keeping their displayed radii compact",
            "presentation_radius_multiplier": crate::presentation::DisplayScale::MINOR_MOON_PRESENTATION_RADIUS_MULTIPLIER,
            "host_local_orbit_mapping": "Presentation minor-moon centers and paths use the host display-radius / host physical-radius factor, preserving their radial position relative to the host and its ring; Adaptive ring-host moonlets retain their existing ring-aligned mapping",
            "shape_descriptor": "generator_version plus deterministic u64 seed; drives a cached seeded mesh with triaxial, bilobate, impact-sculpted, faceted, or equatorial-ridge morphology",
            "shape_presentation": "bodies[].minor_body_shape_presentation reports deterministic morphology, shader surface kind, local axis scales and its dominant feature axis, the spin-invariant interaction envelope semiaxes in body radii, the proxy's attached mesh asset, cached LOD match and vertex bounds, mesh generator version, four available LOD levels, cache state, and whether this body owns the active close-up context",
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
            "closeup_frame": "game.inspect.minor_body_closeup; in Adaptive mode minor-moon radius blends from focus-entry to minimum camera distance in log space, in step with the zoom, before reaching physical scale. The shared camera-relative render origin follows the focused minor body and subtracts DVec3 positions before f32 conversion, while other bodies, orbit paths, and ring systems remain available. Changing scale mode applies immediately and smoothly retargets the camera. Zooming out follows the Adaptive distance curve; ReturnToOverview remains an explicit camera action",
            "mesh_cache": "bounded to 128 shape descriptors; four cached LODs per descriptor, with the highest level capped at 5,120 triangles",
        },
        "unresolved_body_markers": {
            "body_diameter_threshold_px": MAX_UNRESOLVED_BODY_DIAMETER_PX,
            "target_marker_diameter_px": UNRESOLVED_MARKER_DIAMETER_PX,
            "full_marker_strength_below_body_diameter_px": FULL_MARKER_BODY_DIAMETER_PX,
            "pixel_flux_estimate_for_alpha": {
                "minimum": MIN_MARKER_PIXEL_FLUX,
                "full_strength": FULL_MARKER_PIXEL_FLUX,
                "reference": "one fully illuminated white pixel under one solar luminosity at 1 AU"
            },
            "reflectance": "linear luminance of the generated base-color palette; a visual proxy, not an authored physical albedo",
            "illumination_and_phase": "stellar luminosity and physical star distance, weighted by a Lambert diffuse-sphere phase function",
            "game_inspect_field": "bodies[].unresolved_body_marker"
        },
        "minor_moon_ring_wake_schema": minor_moon_ring_wake_schema,
        "minor_moon_generation_settings": {
            "count_per_planet": "inclusive support for the host-conditioned Poisson count; default 0..=200",
            "rocky_host_count_rate": "base Poisson mean for rocky hosts before host-mass scaling; default 0.7",
            "gas_giant_count_rate": "base Poisson mean for unringed gas giants; default 100",
            "ringed_gas_giant_count_rate": "base Poisson mean for ringed gas giants; default 140",
            "host_mass_count_exponent": "expected count scales as (host mass / Earth or Jupiter mass)^exponent; default 0.12",
            "radius_m": "physical radius support, default 3,000..30,000 m",
            "size_distribution_exponent": "differential radius law dN/dR ∝ R^-exponent; default 2.8, favoring smaller bodies",
            "material_density_families_kg_m3": {
                "porous_ice": [300, 1200],
                "ice_rock_mixture": [700, 2500],
                "carbonaceous_rock": [1000, 3500],
                "silicate_rock": [2200, 6000],
                "metal_rich_rock": [5000, 10000]
            },
            "density_kg_m3": "allowed bulk-density support; a composition category is sampled first and its density range is intersected with these bounds; default 300..10,000 kg/m^3",
            "cold_eccentricity": "low-e range for regular bodies; ring-plane bodies are additionally capped so their full radial orbit remains inside the stable ring annulus; default 0..=0.04",
            "high_eccentricity_probability": "per-body chance of the irregular, high-e class when stable bounds permit; default 0.15",
            "high_eccentricity": "irregular satellite eccentricity support; default 0.10..=0.55",
            "orbital_plane_tilt_std_dev_rad": "Rayleigh spread around the host equator for regular bodies; default 2.5 degrees",
            "ring_plane_tilt_std_dev_rad": "Rayleigh spread for the optional third ring-plane moonlet; the two baseline embedded bodies are coplanar with the host equator; default 0.35 degrees",
            "ring_plane_orbit_probability": "chance to add a third ring-plane moonlet near the outer part of a ringed host's annulus, in addition to two baseline embedded bodies when a stable ring overlap and population capacity exist; default 0.70",
            "regular_tidal_lock_probability": "chance that a regular moon receives a synchronous spin state; default 0.45",
            "ring_plane_tidal_lock_probability": "chance that a near-ring-plane moonlet receives a synchronous spin state; default 0.95",
            "spin_period_s": "logarithmically sampled spin-period support, floored at an approximate rubble-pile breakup period; default 7,200..86,400 s",
            "body_inspection_fields": "bodies[].minor_moon_properties reports composition, regular/irregular/ring-plane orbit class, and synchronous-spin status; bulk density, orbit elements and spin remain separately inspectable"
        },
        "body_presentation_schema": {
            "bodies[].kind": "star, brown-dwarf, white-dwarf, neutron-star, black-hole, rocky-planet, gas-giant, rocky-moon, icy-moon, or minor-moon",
            "bodies[].central_object_presentation": "bounded derived input for every system center: kind, deterministic profile version/seed, physical mass/radius, intrinsic and emitted luminosity, derived effective temperature, emission source, and optional black-hole accretion-disk luminosity; null for non-center bodies",
            "bodies[].central_object_presentation.effective_temperature_k": "derived from intrinsic bolometric luminosity and physical radius for stars and compact remnants; null for black holes without a photosphere",
            "bodies[].central_object_presentation.physical_radius_m": "authoritative physical radius; for black-hole fixtures this currently follows the nonrotating Schwarzschild event-horizon approximation",
            "bodies[].stellar_illumination_visibility": "flux-weighted stellar visibility at the body center after selected body and ring blockers",
            "bodies[].parent_shadow_enabled": "whether the body is a moon with a rocky-planet or gas-giant parent; those parent shadows are included in general stellar occlusion",
            "bodies[].star_presentation.derived_mk_class": "approximate current MK-style interpretation with label, spectral class, subtype, luminosity class and physical_basis; null when current values do not fit the ordinary-star classifier",
            "bodies[].star_presentation.derived_mk_class.source": "current_physical_record; mass, radius and luminosity edits are reflected on the next inspection"
        },
        "compact_object_scale_schema": presentation_schema::compact_object_scale_schema(),
        "brown_dwarf_presentation_schema": presentation_schema::brown_dwarf_presentation_schema(),
        "stellar_inspection_schema": {
            "system.stellar_population": "normalized population weights used for the current generated system",
            "system.star_like_object_weights": "normalized game-population weights used for single-center kind selection",
            "system.accretion_disks": "resolved disk presence, source, luminosity, extent, planet-surface clearance, and system-plane alignment priors",
            "system.stellar_reference_data_version": "version of embedded stellar reference data and interpolation rules",
            "system.generator_version": "version of deterministic system-generation behavior, including the population-selection algorithm"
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
            "force_innermost_gas_giant_ring": "overrides.force_innermost_gas_giant_ring; boolean, default false; forces the smallest-semimajor-axis gas giant and errors if no gas giant or eligible stable ring profile exists"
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
            "seed": "u64; deterministic with the same normalized config, generator version, and local name-list catalog data",
            "config": "GenerationConfig with name_draw_policy (unique by default or allow_redraws), an optional star_like_object_fixture (brown_dwarf, white_dwarf, neutron_star, accreting_neutron_star, isolated_black_hole, or accreting_black_hole) for deterministic one-center visual-development fixtures; otherwise star_like_object_weights for single-center kind selection, accretion_disks for disk priors and physical clearance, profile_weights for system and planet architecture, an independent stellar_population.weights prior for ordinary MK stars, optional class-conditioned stellar physical constraints, physical overrides, ring settings, gas_giant_appearance controls, and a separate minor_moons settings object"
        },
        "major_moon_population_schema": {
            "body_field": "bodies[].major_moon_population; present on generated rocky planets and gas giants",
            "occurrence_probability": "host-type prior probability that the host receives a sampled satellite mass budget",
            "mass_budget_fraction": "sampled fraction of host mass reserved for regular major moons; zero when the occurrence draw fails",
            "budget_kg": "sampled total major-moon mass budget in kilograms",
            "generated_mass_kg": "sum of the generated major-moon masses in kilograms",
            "unused_mass_kg": "remaining budget after orbital capacity, size support and safety limits are applied",
            "generated_count": "number of generated major moons around this host",
            "stable_orbit_capacity": "conservative maximum number of siblings supported by the generated stable annulus and eccentricity prior",
            "stable_annulus_inner_m and stable_annulus_outer_m": "pericenter-safe and apocenter-safe semimajor-axis bounds in meters; null when no stable annulus exists"
        },
        "major_moon_generation_settings": {
            "overrides.major_moons": "optional full override for rocky and gas-giant host occurrence probabilities, budget-fraction ranges, candidate mass ranges, material probability and material-conditioned density ranges",
            "default_gas_giant_budget_fraction": "profile prior centered near 1e-4; wide seeded support allows unusual systems",
            "default_rocky_host_occurrence_probability": "low profile prior; rocky-host budget fractions use a separate range from gas giants",
            "mass_sampling": "sampled major-moon masses consume a per-host budget; physical radius is derived from mass and material-conditioned density",
            "orbital_limits": "stable host Hill and Roche bounds, complete dense-ring exclusion with satellite-Hill clearance, and mass-aware mutual-Hill sibling spacing"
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
