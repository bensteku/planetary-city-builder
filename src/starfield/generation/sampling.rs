use super::super::{
    StarfieldOffsetM, StarfieldOriginPlacement, StarfieldPositionM, generate_starfield_fixtures,
};
use super::population_fit;
use super::{
    GeneratedStarfield, STARFIELD_GENERATOR_VERSION, StarfieldGenerationSettings,
    StarfieldSourceId, SyntheticBackgroundStar,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

const STARFIELD_RNG_DOMAIN: u64 = 0x5354_4152_4649_454c;
const STAGE_ORIGIN_DIRECTION: u8 = 1;
const STAGE_ORIGIN_DISTANCE: u8 = 2;
const STAGE_SOURCE_DIRECTION: u8 = 3;
const STAGE_SOURCE_DISTANCE: u8 = 4;
const STAGE_SOURCE_MAGNITUDE: u8 = 5;
const STAGE_SOURCE_COLOR: u8 = 6;

pub(super) fn generate(seed: u64, settings: StarfieldGenerationSettings) -> GeneratedStarfield {
    let mut origin_direction_rng = rng_for(seed, STAGE_ORIGIN_DIRECTION, 0);
    let origin_direction = sample_uniform_galactic_plane_direction(&mut origin_direction_rng);
    let origin_distance_m = sample_uniform_range(
        rng_for(seed, STAGE_ORIGIN_DISTANCE, 0),
        settings.origin_distance_from_sol_m.min_m,
        settings.origin_distance_from_sol_m.max_m,
    );
    let origin_placement = StarfieldOriginPlacement {
        sol_to_origin_m: StarfieldOffsetM::new(
            origin_direction.x * origin_distance_m,
            origin_direction.y * origin_distance_m,
            origin_direction.z * origin_distance_m,
        ),
    };

    generate_at_origin(seed, settings, origin_placement)
}

pub(super) fn generate_at_origin(
    seed: u64,
    settings: StarfieldGenerationSettings,
    origin_placement: StarfieldOriginPlacement,
) -> GeneratedStarfield {
    let mut synthetic_stars = Vec::with_capacity(settings.source_count as usize);
    for source_index in 0..settings.source_count {
        let id = StarfieldSourceId(source_index);
        let stream_id = u64::from(source_index);
        let mut direction_rng = rng_for(seed, STAGE_SOURCE_DIRECTION, stream_id);
        let direction = population_fit::sample_direction(&mut direction_rng);
        let mut distance_rng = rng_for(seed, STAGE_SOURCE_DISTANCE, stream_id);
        let distance_m = population_fit::sample_background_distance_m(
            &mut distance_rng,
            settings.background_distance_from_origin_m,
        );
        let mut magnitude_rng = rng_for(seed, STAGE_SOURCE_MAGNITUDE, stream_id);
        let apparent_magnitude_g = population_fit::sample_apparent_magnitude_g(&mut magnitude_rng);
        let mut color_rng = rng_for(seed, STAGE_SOURCE_COLOR, stream_id);
        let bp_rp_color_index = population_fit::sample_bp_rp_color(&mut color_rng);

        synthetic_stars.push(SyntheticBackgroundStar {
            id,
            position_m: StarfieldPositionM::new(
                direction.x * distance_m,
                direction.y * distance_m,
                direction.z * distance_m,
            ),
            apparent_magnitude_g,
            bp_rp_color_index,
        });
    }

    GeneratedStarfield {
        seed,
        generator_version: STARFIELD_GENERATOR_VERSION,
        settings,
        origin_placement,
        synthetic_stars,
        fixtures: generate_starfield_fixtures(origin_placement),
    }
}

#[derive(Clone, Copy)]
struct UnitDirection {
    x: f64,
    y: f64,
    z: f64,
}

fn sample_uniform_galactic_plane_direction(rng: &mut ChaCha8Rng) -> UnitDirection {
    let longitude_rad = rng.random_range(0.0_f64..std::f64::consts::TAU);
    UnitDirection {
        x: longitude_rad.cos(),
        y: longitude_rad.sin(),
        z: 0.0,
    }
}

fn sample_uniform_range(mut rng: ChaCha8Rng, minimum: f64, maximum: f64) -> f64 {
    if minimum == maximum {
        minimum
    } else {
        rng.random_range(minimum..=maximum)
    }
}

fn rng_for(seed: u64, stage: u8, object_id: u64) -> ChaCha8Rng {
    let domain_seed = seed ^ STARFIELD_RNG_DOMAIN ^ u64::from(STARFIELD_GENERATOR_VERSION);
    let seed_bytes = domain_seed.to_le_bytes();
    let mut expanded_seed = [0_u8; 32];
    for chunk in expanded_seed.chunks_exact_mut(seed_bytes.len()) {
        chunk.copy_from_slice(&seed_bytes);
    }

    let mut rng = ChaCha8Rng::from_seed(expanded_seed);
    rng.set_stream((u64::from(stage) << 56) | object_id);
    rng
}
