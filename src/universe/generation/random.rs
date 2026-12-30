use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::super::model::{BodyPath, CountRange, OrbitalFrameId, ValueRange};

#[derive(Clone, Copy)]
#[repr(u8)]
pub(super) enum GenerationStage {
    PlanetCount = 1,
    PlanetKind = 5,
    PlanetPhysical = 6,
    PlanetOrbitAxis = 7,
    PlanetOrbitPhase = 8,
    MoonKind = 9,
    MoonPhysical = 10,
    MoonOrbitAxis = 11,
    MoonOrbitPhase = 12,
    PlanetOrbitShape = 13,
    PlanetOrbitOrientation = 14,
    MoonOrbitShape = 15,
    MoonOrbitOrientation = 16,
    PlanetOrbitPlane = 17,
    StarCount = 18,
    StarSpinPeriod = 22,
    StarSpinPole = 23,
    StarSpinPhase = 24,
    PlanetSpinPeriod = 25,
    PlanetSpinPole = 26,
    PlanetSpinPhase = 27,
    FrameOrbitShape = 29,
    FrameOrbitOrientation = 30,
    FrameOrbitPhase = 31,
    MoonTidalLock = 34,
    MoonSpinPeriod = 35,
    MoonSpinDirection = 36,
    MoonSpinPhase = 37,
    RingOccurrence = 38,
    RingMaterial = 39,
    RingProfile = 40,
    RingStructure = 41,
    RingPhase = 42,
    MoonOrbitPlane = 43,
    MinorMoonCount = 44,
    MinorMoonPhysical = 45,
    MinorMoonOrbitMode = 46,
    MinorMoonOrbitShape = 47,
    MinorMoonOrbitOrientation = 49,
    MinorMoonOrbitPhase = 50,
    MinorMoonOrbitPlane = 51,
    MinorMoonSpin = 52,
    MinorMoonShape = 53,
    MinorMoonMaterial = 54,
    MinorMoonSpinPole = 55,
    MinorMoonRingPlane = 56,
    MinorMoonTidalLock = 57,
    MoonBudget = 58,
    MoonMass = 59,
    PlanetOrbitArchitecture = 60,
    StarPopulationClass = 61,
    StarPopulationPhysical = 62,
    StarLikeFixturePhysical = 63,
    StarLikeFixtureSpin = 64,
    StarLikeFixtureAccretion = 65,
    StarLikeObjectKind = 66,
    StarLikeObjectPhysical = 67,
    StarLikeObjectSpin = 68,
    StarLikeObjectDiskPresence = 69,
    StarLikeObjectDiskProperties = 70,
    StarLikeObjectDiskSource = 71,
    StarLikeObjectDiskOrientation = 72,
}

pub(super) fn sample_profiled_count(
    rng: &mut ChaCha8Rng,
    range: CountRange,
    probabilities: [f64; 3],
) -> u8 {
    let total: f64 = (range.min..=range.max)
        .map(|count| probabilities[usize::from(count - 1)])
        .sum();
    if total <= 0.0 {
        return sample_count(rng, range);
    }
    let mut draw = rng.random_range(0.0..total);
    for count in range.min..=range.max {
        let probability = probabilities[usize::from(count - 1)];
        if draw < probability {
            return count;
        }
        draw -= probability;
    }
    range.max
}

pub(super) fn sample_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

pub(super) fn sample_log_range(rng: &mut ChaCha8Rng, range: ValueRange) -> f64 {
    (rng.random_range(range.min.ln()..=range.max.ln())).exp()
}

/// Sample a bounded normal draw in log10 space, centered on the range's geometric midpoint.
pub(super) fn sample_log_normal_range(
    rng: &mut ChaCha8Rng,
    range: ValueRange,
    standard_deviation_dex: f64,
) -> f64 {
    if range.min == range.max || standard_deviation_dex <= f64::EPSILON {
        return 10.0_f64.powf(0.5 * (range.min.log10() + range.max.log10()));
    }
    let minimum = range.min.log10();
    let maximum = range.max.log10();
    let mean = 0.5 * (minimum + maximum);
    for _ in 0..64 {
        let u1 = rng.random::<f64>().max(f64::MIN_POSITIVE);
        let u2 = rng.random::<f64>();
        let normal = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        let sample = mean + standard_deviation_dex * normal;
        if sample >= minimum && sample <= maximum {
            return 10.0_f64.powf(sample);
        }
    }
    sample_log_range(rng, range)
}

/// Draw from a bounded eccentricity law p(e) proportional to e^power.
pub(super) fn sample_eccentricity_power_law(
    rng: &mut ChaCha8Rng,
    range: ValueRange,
    power: f64,
) -> f64 {
    let integral_power = power + 1.0;
    let minimum = range.min.powf(integral_power);
    let maximum = range.max.powf(integral_power);
    (minimum + rng.random::<f64>() * (maximum - minimum)).powf(1.0 / integral_power)
}

pub(super) fn sample_count(rng: &mut ChaCha8Rng, range: CountRange) -> u8 {
    if range.min == range.max {
        range.min
    } else {
        rng.random_range(range.min..=range.max)
    }
}

pub(super) fn rng_for(seed: u64, path: BodyPath, stage: GenerationStage) -> ChaCha8Rng {
    let path_key = match path {
        BodyPath::Star => 0,
        BodyPath::StarCompanion { index } => (3_u64 << 32) | u64::from(index),
        BodyPath::Planet { index } => (1_u64 << 32) | u64::from(index),
        BodyPath::Moon {
            planet_index,
            moon_index,
        } => (2_u64 << 32) | (u64::from(planet_index) << 16) | u64::from(moon_index),
        BodyPath::MinorMoon {
            planet_index,
            minor_index,
        } => (5_u64 << 32) | (u64::from(planet_index) << 16) | u64::from(minor_index),
    };
    rng_for_key(seed, path_key, stage)
}

pub(super) fn rng_for_frame(
    seed: u64,
    frame: OrbitalFrameId,
    stage: GenerationStage,
) -> ChaCha8Rng {
    rng_for_key(seed, (4_u64 << 32) | u64::from(frame.index), stage)
}

fn rng_for_key(seed: u64, path_key: u64, stage: GenerationStage) -> ChaCha8Rng {
    let seed_bytes = seed.to_le_bytes();
    let mut expanded_seed = [0_u8; 32];
    for chunk in expanded_seed.chunks_exact_mut(seed_bytes.len()) {
        chunk.copy_from_slice(&seed_bytes);
    }

    let stream = (u64::from(stage as u8) << 56) | path_key;
    let mut rng = ChaCha8Rng::from_seed(expanded_seed);
    rng.set_stream(stream);
    rng
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_stable_and_independent_by_stage_and_body_path() {
        let mut first = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        let first_sample: u64 = first.random();

        let mut unrelated = rng_for(
            42,
            BodyPath::Moon {
                planet_index: 1,
                moon_index: 0,
            },
            GenerationStage::MoonPhysical,
        );
        let _: u64 = unrelated.random();

        let mut repeated = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetKind,
        );
        assert_eq!(first_sample, repeated.random::<u64>());

        let mut other_stage = rng_for(
            42,
            BodyPath::Planet { index: 3 },
            GenerationStage::PlanetPhysical,
        );
        assert_ne!(first_sample, other_stage.random::<u64>());
    }
}
