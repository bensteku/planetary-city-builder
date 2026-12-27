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
            "surface_effect": "two rotating, antipodal hotspots with irregular elongated caps, white cores, broken cyan rims and soft blue halos blended into the photosphere; no beam geometry is rendered yet",
            "presentation_spin_axis_tilt_max_deg": 20.0,
            "magnetic_obliquity_deg": [18.0, 55.0],
            "beam_half_angle_deg": [4.0, 12.0],
            "hotspot_angular_radius_deg": [10.0, 22.0],
            "presentation_spin_period_simulation_s": [32.0, 80.0],
            "angular_ranges_are_clearance_limited": true,
            "clearance_rule": "spin-axis tilt + magnetic obliquity + beam half-angle + maximum planet orbital inclination <= 90 degrees - 12 degree margin",
            "inspection_fields": [
                "presentation_spin_axis_system",
                "magnetic_axis_system_at_epoch",
                "hotspot_centers_system_at_current_time",
                "magnetic_obliquity_rad",
                "beam_half_angle_rad",
                "hotspot_shape_elongations",
                "hotspot_shape_orientations_rad",
                "minimum_beam_plane_clearance_rad",
                "beam_geometry_safe"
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
