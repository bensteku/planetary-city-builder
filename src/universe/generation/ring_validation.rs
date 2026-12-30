use super::super::model::{
    BodyRecord, GRAVITATIONAL_CONSTANT, MAX_RING_GAPS, RING_PROFILE_VERSION, RingGenerationOutcome,
    RingMaterial, RingSystemProfile,
};
use super::GenerationError;
use super::orbit_limits::STABLE_HILL_FRACTION;
use super::physical::ensure_positive_finite;
use super::rings::{MAX_ROCHE_EXTENSION_RATIO, MIN_INNER_RADIUS_FACTOR, MIN_RING_WIDTH_RATIO};

pub(super) fn validate_ring_generation(
    host: &BodyRecord,
    outcome: &RingGenerationOutcome,
) -> Result<(), GenerationError> {
    match outcome {
        RingGenerationOutcome::NoOccurrence {
            occurrence_probability,
            occurrence_draw,
        } => {
            if !valid_probability_draw(*occurrence_probability, *occurrence_draw)
                || occurrence_draw < occurrence_probability
            {
                return Err(GenerationError::InvalidDerivedValue(
                    "ring occurrence provenance",
                ));
            }
        }
        RingGenerationOutcome::NoStableRegion {
            occurrence_probability,
            occurrence_draw,
            forced,
            material,
            material_density_kg_m3,
            normal_optical_depth,
            roche_radius_m,
            hill_radius_m,
            stable_outer_bound_m,
            inner_radius_m,
            maximum_outer_radius_m,
        } => {
            if *forced
                || !valid_selection_provenance(*occurrence_probability, *occurrence_draw, *forced)
                || !inner_radius_m.is_finite()
                || *inner_radius_m < MIN_INNER_RADIUS_FACTOR * host.radius_m
                || !maximum_outer_radius_m.is_finite()
                || *maximum_outer_radius_m >= *inner_radius_m * MIN_RING_WIDTH_RATIO
                || !valid_material_density(*material, *material_density_kg_m3)
                || !(0.15..=1.5).contains(normal_optical_depth)
                || !roche_radius_m.is_finite()
                || *roche_radius_m <= 0.0
                || !hill_radius_m.is_finite()
                || *hill_radius_m <= 0.0
                || !stable_outer_bound_m.is_finite()
                || *stable_outer_bound_m > STABLE_HILL_FRACTION * *hill_radius_m
                || *maximum_outer_radius_m > *stable_outer_bound_m
                || *maximum_outer_radius_m > MAX_ROCHE_EXTENSION_RATIO * *roche_radius_m
            {
                return Err(GenerationError::InvalidDerivedValue(
                    "ring stable-region outcome",
                ));
            }
        }
        RingGenerationOutcome::Generated {
            occurrence_probability,
            occurrence_draw,
            forced,
            profile,
        } => {
            if !valid_selection_provenance(*occurrence_probability, *occurrence_draw, *forced) {
                return Err(GenerationError::InvalidDerivedValue(
                    "ring occurrence provenance",
                ));
            }
            validate_ring_profile(host, profile)?;
        }
    }
    Ok(())
}

fn valid_probability_draw(probability: f64, draw: f64) -> bool {
    probability.is_finite()
        && (0.0..=1.0).contains(&probability)
        && draw.is_finite()
        && (0.0..1.0).contains(&draw)
}

fn valid_selection_provenance(probability: f64, draw: Option<f64>, forced: bool) -> bool {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return false;
    }
    match (forced, draw) {
        (true, None) => true,
        (false, Some(draw)) => valid_probability_draw(probability, draw) && draw < probability,
        _ => false,
    }
}

fn validate_ring_profile(
    host: &BodyRecord,
    profile: &RingSystemProfile,
) -> Result<(), GenerationError> {
    let derived_positive_values = [
        ("ring inner radius", profile.inner_radius_m),
        ("ring outer radius", profile.outer_radius_m),
        ("ring Roche radius", profile.roche_radius_m),
        ("ring Hill radius", profile.hill_radius_m),
        ("ring stable outer bound", profile.stable_outer_bound_m),
        ("ring material density", profile.material_density_kg_m3),
        (
            "ring reference mean motion",
            profile.reference_mean_motion_rad_s,
        ),
    ];
    for (name, value) in derived_positive_values {
        ensure_positive_finite(name, value)?;
    }

    let expected_motion = (GRAVITATIONAL_CONSTANT * host.mass_kg
        / (profile.inner_radius_m * profile.outer_radius_m).powf(1.5))
    .sqrt();
    let motion_error =
        (expected_motion - profile.reference_mean_motion_rad_s).abs() / expected_motion;
    let valid_material_density =
        valid_material_density(profile.material, profile.material_density_kg_m3);
    let scalar_controls_valid = (0.15..=1.5).contains(&profile.normal_optical_depth)
        && (0.55..=0.95).contains(&profile.roughness)
        && (0.001..=0.025).contains(&profile.grain_scale_radial_fraction)
        && (0.0..=0.75).contains(&profile.clump_strength)
        && (0.10..=0.60).contains(&profile.facet_slope_rad);
    let gaps_valid = profile.gaps.len() <= usize::from(MAX_RING_GAPS)
        && profile.gaps.iter().enumerate().all(|(index, gap)| {
            let previous_ends_before =
                index == 0 || profile.gaps[index - 1].outer_fraction <= gap.inner_fraction;
            previous_ends_before
                && gap.inner_fraction.is_finite()
                && gap.outer_fraction.is_finite()
                && (0.0..=1.0).contains(&gap.inner_fraction)
                && (0.0..=1.0).contains(&gap.outer_fraction)
                && gap.outer_fraction > gap.inner_fraction
                && gap.residual_optical_depth.is_finite()
                && (0.01..=0.12).contains(&gap.residual_optical_depth)
        });

    if profile.version != RING_PROFILE_VERSION
        || profile.inner_radius_m < MIN_INNER_RADIUS_FACTOR * host.radius_m
        || profile.outer_radius_m <= profile.inner_radius_m
        || profile.stable_outer_bound_m > STABLE_HILL_FRACTION * profile.hill_radius_m
        || profile.outer_radius_m > profile.stable_outer_bound_m
        || profile.outer_radius_m > MAX_ROCHE_EXTENSION_RATIO * profile.roche_radius_m
        || !valid_material_density
        || profile
            .color_srgb
            .iter()
            .any(|color| !color.is_finite() || !(0.0..=1.0).contains(color))
        || !scalar_controls_valid
        || !gaps_valid
        || !profile.phase_at_epoch_rad.is_finite()
        || !(0.0..std::f64::consts::TAU).contains(&profile.phase_at_epoch_rad)
        || !motion_error.is_finite()
        || motion_error > 1.0e-12
    {
        return Err(GenerationError::InvalidDerivedValue("ring profile"));
    }
    Ok(())
}

fn valid_material_density(material: RingMaterial, density_kg_m3: f64) -> bool {
    match material {
        RingMaterial::WaterIce => (450.0..=1_000.0).contains(&density_kg_m3),
        RingMaterial::SilicateRock => (2_200.0..=3_600.0).contains(&density_kg_m3),
        RingMaterial::DustyMix => (1_000.0..=2_200.0).contains(&density_kg_m3),
    }
}
