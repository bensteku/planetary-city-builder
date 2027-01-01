use std::io::Write;
use std::mem::size_of;
use std::time::{Duration, Instant};

use planetary_city_builder::starfield::{
    STARFIELD_POPULATION_FIT_VERSION, SphericalStarfieldBounds, StarfieldDistanceRangeM,
    StarfieldGenerationSettings,
};
use planetary_city_builder::universe::{
    BodyRecord, GenerationConfig, GlobalSystemRecord, GlobalUniverseSettings, HabitabilityCell,
    MAX_GLOBAL_SYSTEM_COUNT, OrbitalFamilyScreen, OrbitalFrameRecord, PlanetHabitabilityAssessment,
    RingGap, RingGenerationOutcome, generate_global_system_catalog,
};

fn main() -> Result<(), String> {
    let Some((seed, system_count, hold_ms)) = parse_args(std::env::args().skip(1))? else {
        return Ok(());
    };
    let settings = GlobalUniverseSettings::new(
        system_count,
        MAX_GLOBAL_SYSTEM_COUNT,
        GenerationConfig::default(),
        StarfieldGenerationSettings {
            bounds: SphericalStarfieldBounds {
                playable_radius_m: 1.0e6,
                background_gap_m: 100.0,
            },
            source_count: 0,
            population_fit_version: STARFIELD_POPULATION_FIT_VERSION,
            origin_distance_from_sol_m: StarfieldDistanceRangeM::new(1.0e16, 2.0e16),
            background_distance_from_origin_m: StarfieldDistanceRangeM::new(1_000_100.0, 2.0e6),
        },
    )
    .map_err(|error| error.to_string())?;

    let started = Instant::now();
    let catalog =
        generate_global_system_catalog(seed, settings).map_err(|error| error.to_string())?;
    let generation_ms = started.elapsed().as_secs_f64() * 1_000.0;
    let mut total_bytes = 0_usize;
    let mut total_bodies = 0_usize;
    let mut total_grid_cells = 0_usize;
    let mut family_systems = 0_usize;
    let mut smallest_record_bytes = usize::MAX;
    let mut largest_record_bytes = 0_usize;

    for record in &catalog {
        let system_bytes = retained_vector_bytes(record);
        total_bytes += system_bytes;
        smallest_record_bytes = smallest_record_bytes.min(system_bytes);
        largest_record_bytes = largest_record_bytes.max(system_bytes);
        total_bodies += record.system().bodies.len();
        let family_count = record.system().habitability_screen.families.len();
        family_systems += usize::from(family_count > 1);
        total_grid_cells += record
            .system()
            .habitability_screen
            .families
            .iter()
            .map(|family| family.cells.capacity())
            .sum::<usize>();
    }

    println!(
        "seed={seed} system_count={} generation_ms={generation_ms:.3} retained_record_vector_bytes={total_bytes} mean_record_bytes={} min_record_bytes={smallest_record_bytes} max_record_bytes={largest_record_bytes} total_bodies={total_bodies} total_grid_cells={total_grid_cells} multi_family_systems={family_systems}",
        catalog.len(),
        total_bytes / catalog.len(),
    );
    std::io::stdout()
        .flush()
        .map_err(|error| format!("could not flush profile output: {error}"))?;
    std::thread::sleep(Duration::from_millis(hold_ms));
    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Option<(u64, u32, u64)>, String> {
    let mut seed = 824_u64;
    let mut system_count = None;
    let mut hold_ms = 5_000_u64;
    let mut args = args.into_iter();
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--seed" => {
                let value = args.next().ok_or("--seed requires an unsigned integer")?;
                seed = value
                    .parse()
                    .map_err(|_| format!("invalid seed: {value}"))?;
            }
            "--count" => {
                let value = args.next().ok_or("--count requires an unsigned integer")?;
                system_count = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid count: {value}"))?,
                );
            }
            "--hold-ms" => {
                let value = args
                    .next()
                    .ok_or("--hold-ms requires an unsigned integer")?;
                hold_ms = value
                    .parse()
                    .map_err(|_| format!("invalid hold: {value}"))?;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: global_catalog_profile --count <u32> [--seed <u64>] [--hold-ms <u64>]"
                );
                return Ok(None);
            }
            _ => return Err(format!("unknown argument: {argument}")),
        }
    }
    let count = system_count.ok_or("--count is required")?;
    if count == 0 || count > MAX_GLOBAL_SYSTEM_COUNT {
        return Err(format!("--count must be in 1..={MAX_GLOBAL_SYSTEM_COUNT}"));
    }
    if hold_ms > 60_000 {
        return Err("--hold-ms must not exceed 60000".to_owned());
    }
    Ok(Some((seed, count, hold_ms)))
}

fn retained_vector_bytes(record: &GlobalSystemRecord) -> usize {
    let system = record.system();
    let mut bytes = size_of::<GlobalSystemRecord>()
        + system.name.capacity()
        + system.frames.capacity() * size_of::<OrbitalFrameRecord>()
        + system.bodies.capacity() * size_of::<BodyRecord>()
        + system.habitability_screen.families.capacity() * size_of::<OrbitalFamilyScreen>()
        + system.habitability_screen.planet_assessments.capacity()
            * size_of::<PlanetHabitabilityAssessment>();
    for family in &system.habitability_screen.families {
        bytes += family.cells.capacity() * size_of::<HabitabilityCell>();
    }
    for body in &system.bodies {
        bytes += body.name.capacity();
        if let Some(RingGenerationOutcome::Generated { profile, .. }) = &body.ring_generation {
            bytes += profile.gaps.capacity() * size_of::<RingGap>();
        }
    }
    bytes
}
