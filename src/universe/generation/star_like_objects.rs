use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::super::model::{
    AccretionDiskGenerationSettings, AccretionDiskSource, AccretionDiskState, BodyId, BodyKind,
    BodyPath, BodyRecord, GRAVITATIONAL_CONSTANT, ResolvedGenerationConfig, SOLAR_MASS_KG,
    SOLAR_RADIUS_M, SPEED_OF_LIGHT_M_S, SpinState, StarLikeObjectFixture, SystemId, ValueRange,
};
use super::GenerationError;
use super::physical::ensure_body_values;
use super::random::{GenerationStage, rng_for, sample_log_range, sample_range};

const STEFAN_BOLTZMANN_W_M2_K4: f64 = 5.670_374_419e-8;
const JUPITER_RADIUS_M: f64 = 6.991_1e7;
const CHANDRASEKHAR_MASS_SOLAR: f64 = 1.44;
const WHITE_DWARF_RADIUS_SCALE_SOLAR: f64 = 0.0112;
const EDDINGTON_LUMINOSITY_W_PER_SOLAR_MASS: f64 = 1.26e31;

pub(super) fn generate_fixture_body(
    seed: u64,
    system_id: SystemId,
    fixture: StarLikeObjectFixture,
) -> Result<BodyRecord, GenerationError> {
    let (kind, disk_enabled) = match fixture {
        StarLikeObjectFixture::BrownDwarf => (BodyKind::BrownDwarf, false),
        StarLikeObjectFixture::WhiteDwarf => (BodyKind::WhiteDwarf, false),
        StarLikeObjectFixture::NeutronStar => (BodyKind::NeutronStar, false),
        StarLikeObjectFixture::AccretingNeutronStar => (BodyKind::NeutronStar, true),
        StarLikeObjectFixture::IsolatedBlackHole => (BodyKind::BlackHole, false),
        StarLikeObjectFixture::AccretingBlackHole => (BodyKind::BlackHole, true),
    };
    generate_body(seed, system_id, kind, None, disk_enabled)
}

pub(super) fn generate_population_body(
    seed: u64,
    system_id: SystemId,
    kind: BodyKind,
    settings: &ResolvedGenerationConfig,
) -> Result<BodyRecord, GenerationError> {
    let mut presence_rng = rng_for(
        seed,
        BodyPath::Star,
        GenerationStage::StarLikeObjectDiskPresence,
    );
    let disk_probability = match kind {
        BodyKind::NeutronStar => settings.accretion_disks.neutron_star_probability,
        BodyKind::BlackHole => 1.0,
        _ => 0.0,
    };
    let disk_enabled = disk_probability >= 1.0
        || (disk_probability > 0.0 && presence_rng.random_bool(disk_probability));
    generate_body(
        seed,
        system_id,
        kind,
        Some(settings.accretion_disks),
        disk_enabled,
    )
}

fn generate_body(
    seed: u64,
    system_id: SystemId,
    kind: BodyKind,
    disk_settings: Option<AccretionDiskGenerationSettings>,
    disk_enabled: bool,
) -> Result<BodyRecord, GenerationError> {
    let path = BodyPath::Star;
    let fixture_mode = disk_settings.is_none();
    let physical_stage = if fixture_mode {
        GenerationStage::StarLikeFixturePhysical
    } else {
        GenerationStage::StarLikeObjectPhysical
    };
    let spin_stage = if fixture_mode {
        GenerationStage::StarLikeFixtureSpin
    } else {
        GenerationStage::StarLikeObjectSpin
    };
    let mut physical_rng = rng_for(seed, path, physical_stage);
    let (mass_kg, radius_m, luminosity_w) = sample_physical_properties(&mut physical_rng, kind);

    ensure_body_values(mass_kg, radius_m)?;
    let mut spin_rng = rng_for(seed, path, spin_stage);
    let spin = if kind == BodyKind::NeutronStar {
        let period_s = sample_log_range(&mut spin_rng, ValueRange::new(0.0015, 8.5));
        sampled_spin(&mut spin_rng, std::f64::consts::TAU / period_s)
    } else if kind == BodyKind::BrownDwarf {
        let period_s = sample_log_range(&mut spin_rng, ValueRange::new(10_800.0, 172_800.0));
        sampled_spin(&mut spin_rng, std::f64::consts::TAU / period_s)
    } else if kind == BodyKind::WhiteDwarf {
        let period_s = sample_log_range(&mut spin_rng, ValueRange::new(1_800.0, 864_000.0));
        sampled_spin(&mut spin_rng, std::f64::consts::TAU / period_s)
    } else {
        SpinState::default()
    };

    let accretion_disk = if disk_enabled {
        let defaults = AccretionDiskGenerationSettings::default();
        let settings = disk_settings.unwrap_or(defaults);
        let mut accretion_rng = rng_for(
            seed,
            path,
            if fixture_mode {
                GenerationStage::StarLikeFixtureAccretion
            } else {
                GenerationStage::StarLikeObjectDiskProperties
            },
        );
        Some(sample_accretion_disk(
            &mut accretion_rng,
            kind,
            mass_kg,
            radius_m,
            settings,
            if fixture_mode {
                AccretionDiskSource::FallbackDebris
            } else {
                sample_disk_source(seed, kind, settings)
            },
            sample_accretion_disk_pole(seed, settings),
        ))
    } else {
        None
    };
    let luminosity_w = kind.has_intrinsic_luminosity().then_some(luminosity_w);
    if luminosity_w.is_some_and(|luminosity| !luminosity.is_finite() || luminosity <= 0.0) {
        return Err(GenerationError::InvalidDerivedValue(
            "star-like fixture luminosity",
        ));
    }

    let id = BodyId::star(system_id);
    Ok(BodyRecord {
        id,
        name: id.to_string(),
        parent: None,
        parent_frame: None,
        kind,
        mass_kg,
        radius_m,
        luminosity_w,
        luminosity_is_override: false,
        radius_is_override: false,
        mass_is_override: false,
        spin,
        spin_is_override: false,
        accretion_disk,
        orbit: None,
        orbit_is_override: false,
        minor_body_shape: None,
        minor_moon_properties: None,
        ring_generation: None,
        major_moon_population: None,
    })
}

fn sample_physical_properties(rng: &mut ChaCha8Rng, kind: BodyKind) -> (f64, f64, f64) {
    match kind {
        BodyKind::BrownDwarf => {
            let mass_kg = sample_range(
                rng,
                ValueRange::new(0.013 * SOLAR_MASS_KG, 0.075 * SOLAR_MASS_KG),
            );
            let radius_m = sample_range(rng, ValueRange::new(0.80, 1.20)) * JUPITER_RADIUS_M;
            let temperature_k = sample_log_range(rng, ValueRange::new(350.0, 2_500.0));
            (
                mass_kg,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        BodyKind::WhiteDwarf => {
            let mass_solar = sample_range(rng, ValueRange::new(0.45, 1.20));
            let radius_ratio = ((CHANDRASEKHAR_MASS_SOLAR / mass_solar).powf(2.0 / 3.0)
                - (mass_solar / CHANDRASEKHAR_MASS_SOLAR).powf(2.0 / 3.0))
            .sqrt();
            let radius_m = WHITE_DWARF_RADIUS_SCALE_SOLAR * radius_ratio * SOLAR_RADIUS_M;
            let temperature_k = sample_log_range(rng, ValueRange::new(4_000.0, 150_000.0));
            (
                mass_solar * SOLAR_MASS_KG,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        BodyKind::NeutronStar => {
            let mass_kg = sample_range(rng, ValueRange::new(1.1, 2.2)) * SOLAR_MASS_KG;
            let radius_m = sample_range(rng, ValueRange::new(10_000.0, 14_000.0));
            let temperature_k = sample_log_range(rng, ValueRange::new(100_000.0, 2_000_000.0));
            (
                mass_kg,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        BodyKind::BlackHole => {
            let mass_kg = sample_log_range(
                rng,
                ValueRange::new(3.0 * SOLAR_MASS_KG, 100.0 * SOLAR_MASS_KG),
            );
            let radius_m = crate::universe::black_hole_event_horizon_radius_m(mass_kg);
            (mass_kg, radius_m, 0.0)
        }
        _ => unreachable!("only non-ordinary stellar kinds use this sampler"),
    }
}

fn sample_accretion_disk(
    rng: &mut ChaCha8Rng,
    kind: BodyKind,
    mass_kg: f64,
    radius_m: f64,
    settings: AccretionDiskGenerationSettings,
    source: AccretionDiskSource,
    pole_system: [f64; 3],
) -> AccretionDiskState {
    let eddington_fraction_range = match kind {
        BodyKind::NeutronStar => settings.neutron_star_eddington_fraction,
        BodyKind::BlackHole => settings.black_hole_eddington_fraction,
        _ => unreachable!("only compact objects can have accretion disks"),
    };
    let eddington_fraction = sample_log_range(rng, eddington_fraction_range);
    let inner_radius_m = match kind {
        BodyKind::NeutronStar => radius_m,
        BodyKind::BlackHole => 6.0 * GRAVITATIONAL_CONSTANT * mass_kg / SPEED_OF_LIGHT_M_S.powi(2),
        _ => unreachable!("only compact objects can have accretion disks"),
    };
    let outer_radius_m = match kind {
        BodyKind::NeutronStar => sample_log_range(rng, settings.neutron_star_outer_radius_m),
        BodyKind::BlackHole => {
            let gravitational_radius_m =
                GRAVITATIONAL_CONSTANT * mass_kg / SPEED_OF_LIGHT_M_S.powi(2);
            gravitational_radius_m
                * sample_log_range(rng, settings.black_hole_outer_radius_gravitational_radii)
        }
        _ => unreachable!("only compact objects can have accretion disks"),
    };
    AccretionDiskState {
        source,
        pole_system,
        inner_radius_m,
        outer_radius_m,
        bolometric_luminosity_w: EDDINGTON_LUMINOSITY_W_PER_SOLAR_MASS
            * (mass_kg / SOLAR_MASS_KG)
            * eddington_fraction,
    }
}

fn sample_accretion_disk_pole(seed: u64, settings: AccretionDiskGenerationSettings) -> [f64; 3] {
    let mut rng = rng_for(
        seed,
        BodyPath::Star,
        GenerationStage::StarLikeObjectDiskOrientation,
    );
    let aligned = settings.system_plane_alignment_probability >= 1.0
        || (settings.system_plane_alignment_probability > 0.0
            && rng.random_bool(settings.system_plane_alignment_probability));
    let cos_tilt = if aligned {
        let minimum_cosine = settings.system_plane_alignment_max_tilt_rad.cos();
        if minimum_cosine >= 1.0 {
            1.0
        } else {
            rng.random_range(minimum_cosine..=1.0)
        }
    } else {
        rng.random_range(-1.0_f64..=1.0)
    };
    let azimuth = rng.random_range(0.0..std::f64::consts::TAU);
    let planar = (1.0 - cos_tilt * cos_tilt).max(0.0).sqrt();
    [planar * azimuth.cos(), planar * azimuth.sin(), cos_tilt]
}

fn sample_disk_source(
    seed: u64,
    kind: BodyKind,
    settings: AccretionDiskGenerationSettings,
) -> AccretionDiskSource {
    if kind != BodyKind::BlackHole {
        return AccretionDiskSource::FallbackDebris;
    }
    let mut source_rng = rng_for(
        seed,
        BodyPath::Star,
        GenerationStage::StarLikeObjectDiskSource,
    );
    if source_rng.random_bool(settings.black_hole_ambient_capture_probability) {
        AccretionDiskSource::AmbientCapture
    } else {
        AccretionDiskSource::FallbackDebris
    }
}

fn blackbody_luminosity_w(radius_m: f64, temperature_k: f64) -> f64 {
    4.0 * std::f64::consts::PI * radius_m.powi(2) * STEFAN_BOLTZMANN_W_M2_K4 * temperature_k.powi(4)
}

fn sampled_spin(rng: &mut impl RngExt, angular_speed_rad_s: f64) -> SpinState {
    let axial = rng.random_range(-1.0_f64..=1.0);
    let azimuth = rng.random_range(0.0..std::f64::consts::TAU);
    let planar = (1.0 - axial * axial).sqrt();
    SpinState {
        pole_system: [planar * azimuth.cos(), planar * azimuth.sin(), axial],
        angular_speed_rad_s,
        phase_at_epoch_rad: rng.random_range(0.0..std::f64::consts::TAU),
    }
}

#[cfg(test)]
mod tests;
