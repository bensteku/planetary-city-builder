use rand::RngExt;

use super::super::model::{
    BodyKind, BodyRecord, CountRange, EARTH_MASS_KG, ResolvedGenerationConfig,
    RingGenerationOutcome, SOLAR_LUMINOSITY_W,
};
use super::random::{GenerationStage, rng_for};

pub(super) const MIN_RING_PLANE_MOONLETS: u8 = 2;
const BASELINE_RING_ORBIT_FRACTIONS: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];
const OPTIONAL_RING_ORBIT_FRACTION: f64 = 0.84;
const BASELINE_RING_PLANE_TILT_STD_DEV_RAD: f64 = 0.0;

pub(super) fn sample_population_count(
    seed: u64,
    host: &BodyRecord,
    settings: &ResolvedGenerationConfig,
) -> u8 {
    let path = host.id.path;
    let ringed = matches!(
        host.ring_generation.as_ref(),
        Some(RingGenerationOutcome::Generated { .. })
    );
    let (base_rate, reference_mass) = match host.kind {
        BodyKind::RockyPlanet => (settings.minor_moons.rocky_host_count_rate, EARTH_MASS_KG),
        BodyKind::GasGiant if ringed => (
            settings.minor_moons.ringed_gas_giant_count_rate,
            1.898_13e27,
        ),
        BodyKind::GasGiant => (settings.minor_moons.gas_giant_count_rate, 1.898_13e27),
        _ => return 0,
    };
    let mass_ratio = host.mass_kg / reference_mass;
    let mass_scale = mass_ratio
        .max(f64::MIN_POSITIVE)
        .powf(settings.minor_moons.host_mass_count_exponent);
    let maximum_rate = f64::from(settings.minor_moons.count_per_planet.max);
    let rate = (base_rate * mass_scale).clamp(0.0, maximum_rate);
    let mut rng = rng_for(seed, path, GenerationStage::MinorMoonCount);
    sample_bounded_poisson(&mut rng, settings.minor_moons.count_per_planet, rate)
}

fn sample_bounded_poisson(rng: &mut rand_chacha::ChaCha8Rng, support: CountRange, rate: f64) -> u8 {
    if support.min == support.max || rate == 0.0 {
        return support.min;
    }

    let log_weights: Vec<_> = (support.min..=support.max)
        .map(|count| {
            let count_f64 = f64::from(count);
            if count == 0 {
                0.0
            } else {
                count_f64 * rate.ln() - log_factorial(u32::from(count))
            }
        })
        .collect();
    let maximum_log_weight = log_weights
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let weights: Vec<_> = log_weights
        .iter()
        .map(|log_weight| (log_weight - maximum_log_weight).exp())
        .collect();
    let total_weight: f64 = weights.iter().sum();
    let mut draw = rng.random_range(0.0..total_weight);
    for (offset, weight) in weights.into_iter().enumerate() {
        if draw < weight {
            return support.min + offset as u8;
        }
        draw -= weight;
    }
    support.max
}

fn log_factorial(value: u32) -> f64 {
    (2..=value).map(|factor| f64::from(factor).ln()).sum()
}

pub(super) fn ring_plane_slots(
    seed: u64,
    host: &BodyRecord,
    count: u8,
    ring_band: super::orbit_layout::MoonOrbitBounds,
    stable_bounds: super::orbit_layout::MoonOrbitBounds,
    settings: &ResolvedGenerationConfig,
) -> Vec<(u8, super::minor_moon_orbits::RingPlaneOrbit)> {
    if count == 0 {
        return Vec::new();
    }
    let mut rng = rng_for(seed, host.id.path, GenerationStage::MinorMoonRingPlane);
    let mut target_specs: Vec<(f64, f64)> = BASELINE_RING_ORBIT_FRACTIONS
        .map(|fraction| (fraction, BASELINE_RING_PLANE_TILT_STD_DEV_RAD))
        .to_vec();
    if settings
        .minor_moons
        .ring_plane_orbit_probability
        .is_finite()
        && rng.random_bool(settings.minor_moons.ring_plane_orbit_probability)
    {
        target_specs.push((
            OPTIONAL_RING_ORBIT_FRACTION,
            settings.minor_moons.ring_plane_tilt_std_dev_rad,
        ));
    }

    let ring_log_inner = ring_band.inner_m.ln();
    let ring_log_span = ring_band.outer_m.ln() - ring_log_inner;
    let mut assignments: Vec<(u8, super::minor_moon_orbits::RingPlaneOrbit)> =
        Vec::with_capacity(target_specs.len().min(usize::from(count)));
    for (fraction, tilt_std_dev_rad) in target_specs {
        let target_axis = (ring_log_inner + ring_log_span * fraction).exp();
        let slot = (0..count)
            .filter(|slot| assignments.iter().all(|(assigned, _)| assigned != slot))
            .min_by(|left, right| {
                let left_distance =
                    (expected_axis(stable_bounds, count, *left).ln() - target_axis.ln()).abs();
                let right_distance =
                    (expected_axis(stable_bounds, count, *right).ln() - target_axis.ln()).abs();
                left_distance
                    .total_cmp(&right_distance)
                    .then_with(|| left.cmp(right))
            });
        let Some(slot) = slot else {
            break;
        };
        assignments.push((
            slot,
            super::minor_moon_orbits::RingPlaneOrbit {
                semi_major_axis_m: target_axis,
                ring_inner_radius_m: ring_band.inner_m,
                ring_outer_radius_m: ring_band.outer_m,
                tilt_std_dev_rad,
            },
        ));
    }
    assignments.sort_by_key(|(slot, _)| *slot);
    assignments
}

pub(super) fn expected_axis(
    bounds: super::orbit_layout::MoonOrbitBounds,
    count: u8,
    index: u8,
) -> f64 {
    let fraction = (f64::from(index) + 1.0) / (f64::from(count) + 1.0);
    (bounds.inner_m.ln() + (bounds.outer_m.ln() - bounds.inner_m.ln()) * fraction).exp()
}

pub(super) fn stellar_ice_line_m(total_stellar_luminosity_w: f64) -> f64 {
    2.7 * super::super::model::ASTRONOMICAL_UNIT_M
        * (total_stellar_luminosity_w / SOLAR_LUMINOSITY_W)
            .max(0.0)
            .sqrt()
}
