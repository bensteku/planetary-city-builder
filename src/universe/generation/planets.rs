use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, OrbitalFrameId, OrbitalFrameRecord,
    ResolvedGenerationConfig, SystemId,
};
use super::GenerationError;
use super::orbit_layout::{self, orbit_elements};
use super::physical::{ensure_body_values, ensure_positive_finite, mass_from_radius_and_density};
use super::planet_zones::{choose_planet_orbit_parent, planet_plane};
use super::random::{GenerationStage, rng_for, sample_count, sample_log_range, sample_range};
use super::spin::{SpinStages, generate_spin};

pub(super) fn generate_planets(
    seed: u64,
    id: SystemId,
    star_count: u8,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    planet_parent_frame: Option<OrbitalFrameId>,
    settings: &ResolvedGenerationConfig,
) -> Result<Vec<BodyRecord>, super::GenerationError> {
    let mut count_rng = rng_for(seed, BodyPath::Star, GenerationStage::PlanetCount);
    let sampled_planet_count = sample_count(&mut count_rng, settings.planet_count);
    if sampled_planet_count == 0 {
        return Ok(Vec::new());
    }
    let orbit_parent = choose_planet_orbit_parent(
        seed,
        star_count,
        stars,
        frames,
        planet_parent_frame,
        settings,
    )?;
    let planet_count = sampled_planet_count.min(orbit_parent.maximum_planet_count);
    let planet_orbits =
        orbit_layout::generate_planet_orbits(seed, planet_count, orbit_parent.radius_range_m);

    let mut planets = Vec::with_capacity(usize::from(planet_count));
    for (index, orbit_radius_m) in planet_orbits.into_iter().enumerate() {
        let index = index as u8;
        let path = BodyPath::Planet { index };
        let mut kind_rng = rng_for(seed, path, GenerationStage::PlanetKind);
        let kind = if kind_rng.random_bool(settings.gas_giant_probability) {
            BodyKind::GasGiant
        } else {
            BodyKind::RockyPlanet
        };

        let (radius_range, density_range) = match kind {
            BodyKind::RockyPlanet => (
                settings.rocky_planet_radius_m,
                settings.rocky_planet_density_kg_m3,
            ),
            BodyKind::GasGiant => (
                settings.gas_giant_radius_m,
                settings.gas_giant_density_kg_m3,
            ),
            BodyKind::Star
            | BodyKind::BrownDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::BlackHole
            | BodyKind::RockyMoon
            | BodyKind::IcyMoon
            | BodyKind::MinorMoon => {
                return Err(GenerationError::InvalidDerivedValue("planet kind"));
            }
        };
        let mut physical_rng = rng_for(seed, path, GenerationStage::PlanetPhysical);
        let radius_m = sample_log_range(&mut physical_rng, radius_range);
        let density_kg_m3 = sample_range(&mut physical_rng, density_range);
        let mass_kg = mass_from_radius_and_density(radius_m, density_kg_m3);
        ensure_positive_finite("planet mass", mass_kg)?;
        ensure_body_values(mass_kg, radius_m)?;

        let mut shape_rng = rng_for(seed, path, GenerationStage::PlanetOrbitShape);
        let eccentricity = sample_range(&mut shape_rng, settings.planet_eccentricity);
        let mut orientation_rng = rng_for(seed, path, GenerationStage::PlanetOrbitOrientation);
        let argument_of_periapsis_rad = orientation_rng.random_range(0.0..std::f64::consts::TAU);
        let (inclination_rad, longitude_ascending_node_rad) =
            planet_plane(seed, index, orbit_parent, settings);
        let mut orbit_rng = rng_for(seed, path, GenerationStage::PlanetOrbitPhase);
        let spin_period_range = if kind == BodyKind::GasGiant {
            settings.gas_giant_spin_period_s
        } else {
            settings.rocky_planet_spin_period_s
        };
        let spin = generate_spin(
            seed,
            path,
            SpinStages {
                period: GenerationStage::PlanetSpinPeriod,
                pole: GenerationStage::PlanetSpinPole,
                phase: GenerationStage::PlanetSpinPhase,
            },
            spin_period_range,
            settings.body_spin_tilt_rad,
            0.05,
        );
        let body_id = BodyId::planet(id, index);
        planets.push(BodyRecord {
            id: body_id,
            name: body_id.to_string(),
            parent: orbit_parent.body,
            parent_frame: orbit_parent.frame,
            kind,
            mass_kg,
            radius_m,
            luminosity_w: None,
            luminosity_is_override: false,
            radius_is_override: false,
            mass_is_override: false,
            spin,
            spin_is_override: false,
            accretion_disk: None,
            orbit: Some(orbit_elements(
                orbit_radius_m,
                eccentricity,
                inclination_rad,
                longitude_ascending_node_rad,
                argument_of_periapsis_rad,
                orbit_rng.random_range(0.0..std::f64::consts::TAU),
                None,
            )),
            orbit_is_override: false,
            minor_body_shape: None,
            minor_moon_properties: None,
            ring_generation: None,
            major_moon_population: None,
        });
    }
    Ok(planets)
}
