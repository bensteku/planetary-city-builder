use rand::RngExt;

use super::super::model::{
    BlackHoleAccretionDisk, BodyId, BodyKind, BodyRecord, BodyPath, StarLikeObjectFixture,
    SpinState, SystemId, ValueRange, SOLAR_MASS_KG, SOLAR_RADIUS_M,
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
    let path = BodyPath::Star;
    let mut physical_rng = rng_for(seed, path, GenerationStage::StarLikeFixturePhysical);
    let (kind, mass_kg, radius_m, luminosity_w) = match fixture {
        StarLikeObjectFixture::BrownDwarf => {
            let mass_kg = sample_range(
                &mut physical_rng,
                ValueRange::new(0.013 * SOLAR_MASS_KG, 0.075 * SOLAR_MASS_KG),
            );
            let radius_m =
                sample_range(&mut physical_rng, ValueRange::new(0.80, 1.20)) * JUPITER_RADIUS_M;
            let temperature_k =
                sample_log_range(&mut physical_rng, ValueRange::new(350.0, 2_500.0));
            (
                BodyKind::BrownDwarf,
                mass_kg,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        StarLikeObjectFixture::WhiteDwarf => {
            let mass_solar = sample_range(&mut physical_rng, ValueRange::new(0.45, 1.20));
            let radius_ratio = ((CHANDRASEKHAR_MASS_SOLAR / mass_solar).powf(2.0 / 3.0)
                - (mass_solar / CHANDRASEKHAR_MASS_SOLAR).powf(2.0 / 3.0))
            .sqrt();
            let radius_m = WHITE_DWARF_RADIUS_SCALE_SOLAR * radius_ratio * SOLAR_RADIUS_M;
            let temperature_k =
                sample_log_range(&mut physical_rng, ValueRange::new(4_000.0, 150_000.0));
            (
                BodyKind::WhiteDwarf,
                mass_solar * SOLAR_MASS_KG,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        StarLikeObjectFixture::NeutronStar => {
            let mass_kg = sample_range(&mut physical_rng, ValueRange::new(1.1, 2.2))
                * SOLAR_MASS_KG;
            let radius_m = sample_range(&mut physical_rng, ValueRange::new(10_000.0, 14_000.0));
            let temperature_k =
                sample_log_range(&mut physical_rng, ValueRange::new(100_000.0, 2_000_000.0));
            (
                BodyKind::NeutronStar,
                mass_kg,
                radius_m,
                blackbody_luminosity_w(radius_m, temperature_k),
            )
        }
        StarLikeObjectFixture::IsolatedBlackHole
        | StarLikeObjectFixture::AccretingBlackHole => {
            let mass_kg = sample_log_range(
                &mut physical_rng,
                ValueRange::new(3.0 * SOLAR_MASS_KG, 100.0 * SOLAR_MASS_KG),
            );
            let radius_m = crate::universe::black_hole_event_horizon_radius_m(mass_kg);
            (BodyKind::BlackHole, mass_kg, radius_m, 0.0)
        }
    };

    ensure_body_values(mass_kg, radius_m)?;
    let mut spin_rng = rng_for(seed, path, GenerationStage::StarLikeFixtureSpin);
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

    let black_hole_accretion_disk = if fixture == StarLikeObjectFixture::AccretingBlackHole {
        let mut accretion_rng = rng_for(seed, path, GenerationStage::StarLikeFixtureAccretion);
        let eddington_fraction =
            sample_log_range(&mut accretion_rng, ValueRange::new(1.0e-4, 0.1));
        Some(BlackHoleAccretionDisk {
            bolometric_luminosity_w: EDDINGTON_LUMINOSITY_W_PER_SOLAR_MASS
                * (mass_kg / SOLAR_MASS_KG)
                * eddington_fraction,
        })
    } else {
        None
    };
    let luminosity_w = kind
        .has_intrinsic_luminosity()
        .then_some(luminosity_w);
    if luminosity_w.is_some_and(|luminosity| !luminosity.is_finite() || luminosity <= 0.0) {
        return Err(GenerationError::InvalidDerivedValue(
            "star-like fixture luminosity",
        ));
    }

    Ok(BodyRecord {
        id: BodyId::star(system_id),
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
        black_hole_accretion_disk,
        orbit: None,
        orbit_is_override: false,
        minor_body_shape: None,
        minor_moon_properties: None,
        ring_generation: None,
        major_moon_population: None,
    })
}

fn blackbody_luminosity_w(radius_m: f64, temperature_k: f64) -> f64 {
    4.0 * std::f64::consts::PI
        * radius_m.powi(2)
        * STEFAN_BOLTZMANN_W_M2_K4
        * temperature_k.powi(4)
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
