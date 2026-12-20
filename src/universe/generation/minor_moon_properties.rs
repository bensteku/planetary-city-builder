use rand::RngExt;

use super::super::model::{
    BodyKind, BodyPath, BodyRecord, GRAVITATIONAL_CONSTANT, MINOR_BODY_SHAPE_GENERATOR_VERSION,
    MinorBodyShapeDescriptor, MinorMoonMaterial, MinorMoonOrbitClass, MinorMoonProperties,
    OrbitElements, ResolvedGenerationConfig, SpinState, ValueRange,
};
use super::GenerationError;
use super::minor_moon_population::stellar_ice_line_m;
use super::orbit_layout;
use super::physical::{ensure_body_values, ensure_positive_finite, mass_from_radius_and_density};
use super::random::{GenerationStage, rng_for, sample_log_range, sample_range};

pub(super) struct GeneratedMinorMoonProperties {
    pub mass_kg: f64,
    pub radius_m: f64,
    pub spin: SpinState,
    pub shape: MinorBodyShapeDescriptor,
    pub attributes: MinorMoonProperties,
}

pub(super) fn generate_properties(
    seed: u64,
    path: BodyPath,
    host: &BodyRecord,
    orbit: OrbitElements,
    total_stellar_luminosity_w: f64,
    class: MinorMoonOrbitClass,
    settings: &ResolvedGenerationConfig,
) -> Result<GeneratedMinorMoonProperties, GenerationError> {
    let mut material_rng = rng_for(seed, path, GenerationStage::MinorMoonMaterial);
    let material = sample_material(
        &mut material_rng,
        host,
        total_stellar_luminosity_w,
        class,
        settings.minor_moons.density_kg_m3,
    )?;
    let density_range = material_density_range(material)
        .and_then(|material_range| intersection(material_range, settings.minor_moons.density_kg_m3))
        .ok_or(GenerationError::InvalidDerivedValue(
            "minor moon material density range",
        ))?;
    let density_kg_m3 = sample_range(&mut material_rng, density_range);

    let mut physical_rng = rng_for(seed, path, GenerationStage::MinorMoonPhysical);
    let radius_m = sample_power_law_radius(
        &mut physical_rng,
        settings.minor_moons.radius_m,
        settings.minor_moons.size_distribution_exponent,
    );
    let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
    ensure_positive_finite("minor moon mass", mass_kg)?;
    ensure_body_values(mass_kg, radius_m)?;

    let lock_probability = match class {
        MinorMoonOrbitClass::RingPlane => settings.minor_moons.ring_plane_tidal_lock_probability,
        MinorMoonOrbitClass::Regular => settings.minor_moons.regular_tidal_lock_probability,
        MinorMoonOrbitClass::Irregular => 0.0,
    };
    let mut lock_rng = rng_for(seed, path, GenerationStage::MinorMoonTidalLock);
    let is_synchronous = lock_rng.random_bool(lock_probability);
    let spin = if is_synchronous {
        super::spin::tidal_lock_spin(orbit, host.mass_kg, mass_kg)?
    } else {
        let mut spin_rng = rng_for(seed, path, GenerationStage::MinorMoonSpin);
        let sampled_spin_period_s =
            sample_log_range(&mut spin_rng, settings.minor_moons.spin_period_s);
        let rubble_pile_breakup_period_s =
            (3.0 * std::f64::consts::PI / (GRAVITATIONAL_CONSTANT * density_kg_m3)).sqrt();
        let spin_period_s = sampled_spin_period_s.max(1.15 * rubble_pile_breakup_period_s);
        let spin_direction = if spin_rng.random_bool(0.05) {
            -1.0
        } else {
            1.0
        };
        let mut pole_rng = rng_for(seed, path, GenerationStage::MinorMoonSpinPole);
        let pole_system = if class == MinorMoonOrbitClass::Irregular {
            random_spin_pole(&mut pole_rng)
        } else {
            orbit_layout::orbit_pole_system(
                orbit.inclination_rad,
                orbit.longitude_ascending_node_rad,
            )
            .to_array()
        };
        SpinState {
            pole_system,
            angular_speed_rad_s: spin_direction * std::f64::consts::TAU / spin_period_s,
            phase_at_epoch_rad: spin_rng.random_range(0.0..std::f64::consts::TAU),
        }
    };
    let mut shape_rng = rng_for(seed, path, GenerationStage::MinorMoonShape);
    let shape = MinorBodyShapeDescriptor {
        generator_version: MINOR_BODY_SHAPE_GENERATOR_VERSION,
        seed: shape_rng.random(),
    };
    Ok(GeneratedMinorMoonProperties {
        mass_kg,
        radius_m,
        spin,
        shape,
        attributes: MinorMoonProperties {
            material,
            orbit_class: class,
            is_synchronous,
        },
    })
}

fn sample_power_law_radius(
    rng: &mut rand_chacha::ChaCha8Rng,
    range: ValueRange,
    exponent: f64,
) -> f64 {
    if range.min == range.max {
        return range.min;
    }
    if (exponent - 1.0).abs() <= f64::EPSILON {
        return sample_log_range(rng, range);
    }
    let power = 1.0 - exponent;
    let low = range.max.powf(power);
    let high = range.min.powf(power);
    rng.random_range(low..=high).powf(1.0 / power)
}

fn sample_material(
    rng: &mut rand_chacha::ChaCha8Rng,
    host: &BodyRecord,
    total_stellar_luminosity_w: f64,
    class: MinorMoonOrbitClass,
    allowed_density: ValueRange,
) -> Result<MinorMoonMaterial, GenerationError> {
    let beyond_ice_line = host.orbit.is_some_and(|orbit| {
        orbit.semi_major_axis_m >= stellar_ice_line_m(total_stellar_luminosity_w)
    });
    let weights = material_weights(host.kind, beyond_ice_line, class);
    let total_weight: f64 = weights
        .iter()
        .filter(|(material, weight)| {
            *weight > 0.0
                && material_density_range(*material)
                    .and_then(|range| intersection(range, allowed_density))
                    .is_some()
        })
        .map(|(_, weight)| *weight)
        .sum();
    if total_weight <= 0.0 {
        return Err(GenerationError::InvalidDerivedValue(
            "minor moon material selection",
        ));
    }
    let mut draw = rng.random_range(0.0..total_weight);
    for (material, weight) in weights {
        if weight <= 0.0
            || material_density_range(material)
                .and_then(|range| intersection(range, allowed_density))
                .is_none()
        {
            continue;
        }
        if draw < weight {
            return Ok(material);
        }
        draw -= weight;
    }
    Err(GenerationError::InvalidDerivedValue(
        "minor moon material selection",
    ))
}

fn material_weights(
    host_kind: BodyKind,
    beyond_ice_line: bool,
    class: MinorMoonOrbitClass,
) -> [(MinorMoonMaterial, f64); 5] {
    use MinorMoonMaterial as M;
    if class == MinorMoonOrbitClass::RingPlane {
        return [
            (M::PorousIce, 0.65),
            (M::IceRockMixture, 0.29),
            (M::CarbonaceousRock, 0.06),
            (M::SilicateRock, 0.0),
            (M::MetalRichRock, 0.0),
        ];
    }
    match (host_kind, beyond_ice_line) {
        (BodyKind::RockyPlanet, true) => [
            (M::PorousIce, 0.03),
            (M::IceRockMixture, 0.20),
            (M::CarbonaceousRock, 0.22),
            (M::SilicateRock, 0.45),
            (M::MetalRichRock, 0.10),
        ],
        (BodyKind::RockyPlanet, false) => [
            (M::PorousIce, 0.01),
            (M::IceRockMixture, 0.06),
            (M::CarbonaceousRock, 0.28),
            (M::SilicateRock, 0.53),
            (M::MetalRichRock, 0.12),
        ],
        (BodyKind::GasGiant, true) => [
            (M::PorousIce, 0.10),
            (M::IceRockMixture, 0.39),
            (M::CarbonaceousRock, 0.22),
            (M::SilicateRock, 0.24),
            (M::MetalRichRock, 0.05),
        ],
        _ => [
            (M::PorousIce, 0.03),
            (M::IceRockMixture, 0.12),
            (M::CarbonaceousRock, 0.30),
            (M::SilicateRock, 0.43),
            (M::MetalRichRock, 0.12),
        ],
    }
}

fn material_density_range(material: MinorMoonMaterial) -> Option<ValueRange> {
    Some(match material {
        MinorMoonMaterial::PorousIce => ValueRange::new(300.0, 1_200.0),
        MinorMoonMaterial::IceRockMixture => ValueRange::new(700.0, 2_500.0),
        MinorMoonMaterial::CarbonaceousRock => ValueRange::new(1_000.0, 3_500.0),
        MinorMoonMaterial::SilicateRock => ValueRange::new(2_200.0, 6_000.0),
        MinorMoonMaterial::MetalRichRock => ValueRange::new(5_000.0, 10_000.0),
    })
}

fn intersection(left: ValueRange, right: ValueRange) -> Option<ValueRange> {
    let min = left.min.max(right.min);
    let max = left.max.min(right.max);
    (min <= max).then_some(ValueRange::new(min, max))
}

fn random_spin_pole(rng: &mut rand_chacha::ChaCha8Rng) -> [f64; 3] {
    let z: f64 = rng.random_range(-1.0..=1.0);
    let azimuth = rng.random_range(0.0..std::f64::consts::TAU);
    let radius = (1.0 - z * z).sqrt();
    [radius * azimuth.cos(), radius * azimuth.sin(), z]
}
