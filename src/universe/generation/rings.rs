use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, GRAVITATIONAL_CONSTANT, RING_PROFILE_VERSION,
    ResolvedGenerationConfig, RingGap, RingGenerationOutcome, RingMaterial, RingSystemProfile,
};
use super::GenerationError;
use super::orbit_limits;
use super::orbital_host::stellar_orbital_host_mass_kg;
use super::physical::ensure_positive_finite;
use super::random::{GenerationStage, rng_for, sample_log_range, sample_range};

pub(super) const MIN_INNER_RADIUS_FACTOR: f64 = 1.20;
pub(super) const MIN_RING_WIDTH_RATIO: f64 = 1.2;
pub(super) const MAX_ROCHE_EXTENSION_RATIO: f64 = 2.0;
pub(super) const MAX_GAPS: u8 = 4;

pub(super) fn generate_ring_systems(
    seed: u64,
    planets: &mut [BodyRecord],
    stars: &[BodyRecord],
    frames: &[super::super::model::OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<(), GenerationError> {
    let forced_host = if settings.force_innermost_gas_giant_ring {
        Some(innermost_gas_giant(planets).ok_or(GenerationError::MissingForcedRingHost)?)
    } else {
        None
    };

    for planet in planets
        .iter_mut()
        .filter(|planet| planet.kind == BodyKind::GasGiant)
    {
        let stellar_host_mass_kg = stellar_orbital_host_mass_kg(planet, stars, frames)?;
        ensure_positive_finite("stellar host mass for ring limits", stellar_host_mass_kg)?;
        let forced = Some(planet.id) == forced_host;
        let mut occurrence_rng = rng_for(seed, planet.id.path, GenerationStage::RingOccurrence);
        let occurrence_draw = (!forced).then(|| occurrence_rng.random::<f64>());
        let Some(draw) = occurrence_draw else {
            planet.ring_generation = Some(generate_selected_ring(
                seed,
                planet,
                stellar_host_mass_kg,
                settings.ring_system_probability,
                None,
                true,
            )?);
            continue;
        };

        if settings.ring_system_probability == 0.0 || draw >= settings.ring_system_probability {
            planet.ring_generation = Some(RingGenerationOutcome::NoOccurrence {
                occurrence_probability: settings.ring_system_probability,
                occurrence_draw: draw,
            });
            continue;
        }

        planet.ring_generation = Some(generate_selected_ring(
            seed,
            planet,
            stellar_host_mass_kg,
            settings.ring_system_probability,
            Some(draw),
            false,
        )?);
    }
    Ok(())
}

fn innermost_gas_giant(planets: &[BodyRecord]) -> Option<BodyId> {
    planets
        .iter()
        .filter(|planet| planet.kind == BodyKind::GasGiant)
        .min_by(|left, right| {
            left.orbit
                .map(|orbit| orbit.semi_major_axis_m)
                .unwrap_or(f64::INFINITY)
                .total_cmp(
                    &right
                        .orbit
                        .map(|orbit| orbit.semi_major_axis_m)
                        .unwrap_or(f64::INFINITY),
                )
                .then_with(|| left.id.cmp(&right.id))
        })
        .map(|planet| planet.id)
}

fn generate_selected_ring(
    seed: u64,
    planet: &BodyRecord,
    total_stellar_mass_kg: f64,
    occurrence_probability: f64,
    occurrence_draw: Option<f64>,
    forced: bool,
) -> Result<RingGenerationOutcome, GenerationError> {
    let (material, material_density_kg_m3) = sample_material(seed, planet.id.path);
    let (roche_radius_m, hill_radius_m) =
        ring_physical_limits(planet, total_stellar_mass_kg, material_density_kg_m3)?;
    let stable_outer_bound_m = orbit_limits::stable_hill_outer_radius_m(hill_radius_m).ok_or(
        GenerationError::InvalidDerivedValue("ring stable outer bound"),
    )?;

    let mut profile_rng = rng_for(seed, planet.id.path, GenerationStage::RingProfile);
    let profile_seed = profile_rng.random::<u64>();
    let minimum_inner_radius_m = MIN_INNER_RADIUS_FACTOR * planet.radius_m;
    let normal_optical_depth = profile_rng.random_range(0.15_f32..=1.5);
    let roche_extension_ratio = if normal_optical_depth >= 0.9 {
        profile_rng.random_range(0.9..=1.2)
    } else {
        profile_rng.random_range(1.2..=MAX_ROCHE_EXTENSION_RATIO)
    };
    let maximum_outer_radius_m = stable_outer_bound_m.min(roche_extension_ratio * roche_radius_m);

    if !maximum_outer_radius_m.is_finite() {
        return Err(GenerationError::InvalidDerivedValue(
            "ring maximum outer radius",
        ));
    }
    let maximum_inner_multiplier =
        maximum_outer_radius_m / (MIN_RING_WIDTH_RATIO * minimum_inner_radius_m);
    if maximum_inner_multiplier < 1.0 {
        if forced {
            return Err(GenerationError::ForcedRingUnavailable { host: planet.id });
        }
        return Ok(RingGenerationOutcome::NoStableRegion {
            occurrence_probability,
            occurrence_draw,
            forced,
            material,
            material_density_kg_m3,
            normal_optical_depth,
            roche_radius_m,
            hill_radius_m,
            stable_outer_bound_m,
            inner_radius_m: minimum_inner_radius_m,
            maximum_outer_radius_m,
        });
    }

    let inner_multiplier = profile_rng.random_range(1.0..=maximum_inner_multiplier.min(1.08));
    let inner_radius_m = minimum_inner_radius_m * inner_multiplier;
    let minimum_outer_radius_m = MIN_RING_WIDTH_RATIO * inner_radius_m;
    let outer_radius_m = sample_log_range(
        &mut profile_rng,
        super::super::model::ValueRange::new(minimum_outer_radius_m, maximum_outer_radius_m),
    );
    let reference_radius_m = (inner_radius_m * outer_radius_m).sqrt();
    let reference_mean_motion_rad_s =
        (GRAVITATIONAL_CONSTANT * planet.mass_kg / reference_radius_m.powi(3)).sqrt();
    for (name, value) in [
        ("ring inner radius", inner_radius_m),
        ("ring outer radius", outer_radius_m),
        ("ring reference mean motion", reference_mean_motion_rad_s),
    ] {
        ensure_positive_finite(name, value)?;
    }

    let mut structure_rng = rng_for(seed, planet.id.path, GenerationStage::RingStructure);
    let color_srgb = sample_material_color(&mut profile_rng, material);
    let roughness = profile_rng.random_range(0.55_f32..=0.95);
    let grain_scale_radial_fraction = profile_rng.random_range(0.001_f32..=0.025);
    let clump_strength = profile_rng.random_range(0.0_f32..=0.75);
    let facet_slope_rad = profile_rng.random_range(0.10_f32..=0.60);
    let gap_count = structure_rng.random_range(0_u8..=MAX_GAPS);
    let gaps = sample_gaps(&mut structure_rng, gap_count);
    let mut phase_rng = rng_for(seed, planet.id.path, GenerationStage::RingPhase);

    Ok(RingGenerationOutcome::Generated {
        occurrence_probability,
        occurrence_draw,
        forced,
        profile: RingSystemProfile {
            seed: profile_seed,
            version: RING_PROFILE_VERSION,
            inner_radius_m,
            outer_radius_m,
            roche_radius_m,
            hill_radius_m,
            stable_outer_bound_m,
            material,
            material_density_kg_m3,
            color_srgb,
            normal_optical_depth,
            roughness,
            grain_scale_radial_fraction,
            clump_strength,
            facet_slope_rad,
            gaps,
            phase_at_epoch_rad: phase_rng.random_range(0.0..std::f64::consts::TAU),
            reference_mean_motion_rad_s,
        },
    })
}

fn ring_physical_limits(
    planet: &BodyRecord,
    perturbing_mass_kg: f64,
    material_density_kg_m3: f64,
) -> Result<(f64, f64), GenerationError> {
    let orbit = planet
        .orbit
        .ok_or(GenerationError::InvalidDerivedValue("ring host orbit"))?;
    let roche_radius_m =
        orbit_limits::fluid_roche_radius_m(planet.mass_kg, planet.radius_m, material_density_kg_m3)
            .ok_or(GenerationError::InvalidDerivedValue("ring Roche radius"))?;
    let hill_radius_m = orbit_limits::hill_radius_m(orbit, planet.mass_kg, perturbing_mass_kg)
        .ok_or(GenerationError::InvalidDerivedValue("ring Hill radius"))?;
    Ok((roche_radius_m, hill_radius_m))
}

fn sample_material(seed: u64, path: BodyPath) -> (RingMaterial, f64) {
    let mut rng = rng_for(seed, path, GenerationStage::RingMaterial);
    let material = match rng.random_range(0_u8..3) {
        0 => RingMaterial::WaterIce,
        1 => RingMaterial::SilicateRock,
        _ => RingMaterial::DustyMix,
    };
    let range = match material {
        RingMaterial::WaterIce => super::super::model::ValueRange::new(450.0, 1_000.0),
        RingMaterial::SilicateRock => super::super::model::ValueRange::new(2_200.0, 3_600.0),
        RingMaterial::DustyMix => super::super::model::ValueRange::new(1_000.0, 2_200.0),
    };
    (material, sample_range(&mut rng, range))
}

fn sample_material_color(rng: &mut ChaCha8Rng, material: RingMaterial) -> [f32; 3] {
    let range = match material {
        RingMaterial::WaterIce => [[0.62, 0.92], [0.66, 0.94], [0.70, 0.98]],
        RingMaterial::SilicateRock => [[0.38, 0.72], [0.34, 0.66], [0.30, 0.60]],
        RingMaterial::DustyMix => [[0.28, 0.62], [0.24, 0.54], [0.22, 0.45]],
    };
    range.map(|[min, max]| rng.random_range(min..=max))
}

fn sample_gaps(rng: &mut ChaCha8Rng, count: u8) -> Vec<RingGap> {
    let mut gaps = Vec::with_capacity(usize::from(count));
    let spacing = 1.0 / (f32::from(count) + 1.0);
    for index in 0..count {
        let center =
            spacing * (f32::from(index) + 1.0) + rng.random_range(-0.2 * spacing..=0.2 * spacing);
        let width = rng.random_range(0.02_f32..=0.08);
        gaps.push(RingGap {
            inner_fraction: (center - width * 0.5).clamp(0.0, 1.0),
            outer_fraction: (center + width * 0.5).clamp(0.0, 1.0),
            residual_optical_depth: rng.random_range(0.01_f32..=0.12),
        });
    }
    gaps
}
