use serde_json::{Value, json};

use crate::presentation::DisplayScale;
use crate::presentation::scene::{
    NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K,
    NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES, NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K,
    STAR_POINT_CUE_DIAMETER_PX, STAR_POINT_FADE_END_DIAMETER_PX, STAR_POINT_FADE_START_DIAMETER_PX,
};

pub(super) fn compact_object_scale_schema() -> Value {
    json!({
        "presentation_radius_display_units": {
            "white_dwarf": {
                "minimum": DisplayScale::WHITE_DWARF_PRESENTATION_RADIUS_MIN,
                "log_slope_per_ln_earth_radii": DisplayScale::WHITE_DWARF_PRESENTATION_RADIUS_LOG_SLOPE,
                "reference_radius_m": crate::universe::EARTH_RADIUS_M
            },
            "neutron_star": {
                "minimum": DisplayScale::NEUTRON_STAR_PRESENTATION_RADIUS_MIN,
                "log_slope_per_ln_10_km_radii": DisplayScale::NEUTRON_STAR_PRESENTATION_RADIUS_LOG_SLOPE,
                "reference_radius_m": 10_000.0
            }
        },
        "physical_focus_distance_floor_display_units": DisplayScale::MIN_COMPACT_OBJECT_FOCUS_DISTANCE_DISPLAY_UNITS,
        "neutron_star_render_illumination": {
            "temperature_anchors_k": [
                NEUTRON_STAR_ILLUMINATION_MIN_TEMPERATURE_K,
                NEUTRON_STAR_ILLUMINATION_MAX_TEMPERATURE_K
            ],
            "presentation_luminosity_anchors_solar": [
                NEUTRON_STAR_ILLUMINATION_MIN_SOLAR_LUMINOSITIES,
                NEUTRON_STAR_ILLUMINATION_MAX_SOLAR_LUMINOSITIES
            ],
            "mapping": "linear in log effective temperature between anchors; floor clamps outside and does not reduce higher physical luminosity",
            "scope": "renderer illumination only; physical luminosity remains authoritative for world state"
        },
        "neutron_star_pulsar_surface": {
            "surface_effect": "two rotating, antipodal hotspots with irregular elongated caps, white cores, broken cyan rims and soft blue halos blended into the photosphere",
            "presentation_spin_axis_tilt_max_deg": 20.0,
            "magnetic_obliquity_deg": [18.0, 55.0],
            "beam_half_angle_deg": [4.0, 12.0],
            "hotspot_angular_radius_deg": [10.0, 22.0],
            "presentation_spin_period_simulation_s": [32.0, 80.0],
            "beam_visual": {
                "representation": "paired tapered blue-white strands with a dense core and finer threads; layered turbulent motion, distance-dependent phase delay and strand-specific ragged dissolution",
                "seeded_visibility_mix": {
                    "faint_magnetic_trace_probability": 0.75,
                    "faint_visibility_strength": [0.075, 0.22],
                    "bright_composite_probability": 0.25,
                    "bright_visibility_strength": [0.58, 0.92]
                },
                "maximum_phase_delay_periods": [0.32, 0.58],
                "phase_irregularity_fraction_of_half_angle": [0.035, 0.095],
                "global_dither": {
                    "seed_phase_inspection_field": "beam_dither_seed_phase_rad",
                    "mean_bias_components_of_half_angle": {
                        "radial": [0.09, 0.15],
                        "tangent": [-0.075, -0.025]
                    },
                    "noise_amplitude_components_of_half_angle": [0.07, 0.06],
                    "distance_growth_exponent": 1.4,
                    "maximum_combined_offset_of_half_angle": 0.26,
                    "shared_across_strands_per_pole": true
                },
                "system_relative_length_multiplier": [2.6, 3.7],
                "maximum_length_display_units": 20000.0,
                "constrained_geometry_length": "when plane clearance is unsafe, shorten the beam envelope to at most four source radii (and at most eight display units)",
                "per_pole_strands": 3,
                "illumination_effect": "none; beams are unlit additive presentation geometry",
                "visibility_scope": "render-only; no physical luminosity, orbit or gameplay mutation"
            },
            "angular_ranges_are_clearance_limited": true,
            "clearance_rule": "spin-axis tilt + magnetic obliquity + beam half-angle + maximum planet orbital inclination <= 90 degrees - 12 degree margin",
            "inspection_fields": [
                "presentation_spin_axis_system",
                "magnetic_axis_system_at_epoch",
                "hotspot_centers_system_at_current_time",
                "magnetic_obliquity_rad",
                "beam_half_angle_rad",
                "beam_style",
                "beam_visibility_strength",
                "beam_max_phase_delay_simulation_s",
                "beam_length_display_units",
                "hotspot_shape_elongations",
                "hotspot_shape_orientations_rad",
                "minimum_beam_plane_clearance_rad",
                "beam_geometry_safe"
            ]
        },
        "accretion_disk_visual": {
            "applies_to": "neutron stars and black holes with explicit accretion-disk state",
            "geometry": "continuous ray-marched annular volume with animated radial and vertical turbulence; a closed cube is the rasterization proxy",
            "black_hole_lensing": "approximate per-pixel ray bending through an enlarged disk-volume proxy; samples far-side disk emission above and below the central shadow; background stars and bodies are not screen-space distorted",
            "volume_sampling": {
                "neutron_star_outside_steps": 32,
                "neutron_star_inside_steps": 64,
                "black_hole_outside_steps": 128,
                "black_hole_inside_steps": 192,
                "black_hole_proxy_half_height_fraction": 0.34
            },
            "black_hole_shadow_radius_fraction": "inner_radius_fraction * 0.14 * lensing_strength",
            "angular_noise_sampling": "periodic polar embedding so flow and filament fields join continuously at the annulus seam",
            "outer_radius_display_units": "physical scale maps the physical disk outer radius to display units; adaptive and presentation use the seeded display envelope capped at 85% of the nearest planetary periapsis-to-surface clearance",
            "seeded_relative_extent": [0.17, 0.28],
            "inner_radius_fraction": [0.16, 0.25],
            "thickness_fraction": [0.035, 0.075],
            "turbulence_strength": [0.42, 0.78],
            "presentation_rotation_period_simulation_s": [75.0, 165.0],
            "palette": "stylized warm red-orange outer gas and a brighter gold-white inner region; inner tint is conditioned on the disk Eddington fraction",
            "render_emission_gain": [0.58, 1.0],
            "physical_geometry": "physical scale maps the physical outer radius directly; adaptive and presentation visual envelopes are capped inside generated planetary periapsis-to-surface clearance; generation clearance includes the largest supported planet radius",
            "disk_plane_normal_system": "generated disk angular-momentum axis in system coordinates; independent of neutron-star spin and pulsar-beam orientation",
            "illumination": "disk luminosity drives central-source lighting; neutron-star surface luminosity remains intrinsic, with the established render-only surface floor added separately",
            "inspection_fields": [
                "accretion_disk",
                "disk_plane_normal_system",
                "accretion_disk_source",
                "accretion_disk_inner_radius_m",
                "accretion_disk_outer_radius_m",
                "accretion_disk_luminosity_w",
                "visual_profile_seed",
                "outer_radius_display_units",
                "inner_radius_display_units",
                "thickness_display_units",
                "turbulence_strength",
                "presentation_rotation_period_simulation_s",
                "eddington_fraction",
                "lensing_model",
                "lensing_strength",
                "shadow_radius_display_units",
                "lensing_proxy_half_height_fraction",
                "physical_geometry_status"
            ]
        },
        "resolved_to_point_handoff": {
            "fade_start_projected_diameter_px": STAR_POINT_FADE_START_DIAMETER_PX,
            "fade_end_projected_diameter_px": STAR_POINT_FADE_END_DIAMETER_PX,
            "point_cue_diameter_px": STAR_POINT_CUE_DIAMETER_PX,
            "applies_to": ["star", "brown-dwarf", "white-dwarf", "neutron-star"],
            "cue_color": "brown dwarfs use the ATMO atmosphere-spectrum color lookup; other kinds use blackbody-inspired color from effective temperature",
            "cue_brightness": "presentation illumination luminosity with the existing render-space distance attenuation"
        }
    })
}

pub(super) fn brown_dwarf_presentation_schema() -> Value {
    json!({
        "presentation_radius_display_units": {
            "minimum": DisplayScale::BROWN_DWARF_PRESENTATION_RADIUS_MIN,
            "log_slope_per_ln_jupiter_radii": DisplayScale::BROWN_DWARF_PRESENTATION_RADIUS_LOG_SLOPE,
            "reference_radius_m": DisplayScale::BROWN_DWARF_REFERENCE_RADIUS_M
        },
        "color_model": {
            "source": "ATMO 2020 solar-metallicity atmosphere models, log10 surface gravity cgs = 5",
            "temperature_samples_k": [200, 250, 300, 400, 500, 600, 700, 800, 1000, 1200, 1500, 1800, 2000, 2500, 3000],
            "conversion": "published model-spectrum CIE 1931 RGB samples, interpolated in linear sRGB; luminosity is applied separately",
            "limitations": "one gravity and metallicity grid; no cloud-conditioned color or horizontal patchiness"
        },
        "cloud_profile": {
            "cloud_sedimentation_efficiency_samples": [1, 2, 3, 4, 8],
            "cloud_sedimentation_sampling": "uniform over the temperature-conditioned support; a seeded development prior, not an occurrence frequency",
            "temperature_conditioned_support_k": {
                "at_or_above_1400": [1, 2, 3, 4],
                "at_or_below_900": [4, 8],
                "between_thresholds": [1, 2, 3, 4, 8]
            },
            "band_count": [6, 10],
            "band_strength": [0.08, 0.28],
            "turbulence_strength": [0.20, 0.52],
            "storm_count": [1, 2],
            "storm_strength": [0.16, 0.34],
            "cloud_relief_strength": [0.0015, 0.0045],
            "cloud_wind_speed_m_s": [300, 500],
            "cloud_wind_shear": [0.08, 0.24],
            "fine_turnover_multiplier": [0.90, 1.45],
            "status": "seeded visual priors; shader feature strengths are provisional rather than observational measurements"
        },
        "emission_strength": {
            "formula": "clamp(40 * sqrt(intrinsic_luminosity_w / solar_luminosity_w), 0.03, 0.80)",
            "output": "dimensionless shader emission intensity",
            "purpose": "render-space mapping; point-cue brightness separately uses emitted luminosity and distance"
        }
    })
}
