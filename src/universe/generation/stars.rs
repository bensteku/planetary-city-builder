use rand::RngExt;

use super::super::model::{
    BodyId, BodyKind, BodyPath, BodyRecord, MAX_AUTHORED_ORBITAL_RATE_RAD_S,
    MIN_AUTHORED_ORBITAL_RATE_RAD_S, OrbitElements, OrbitalFrameId, OrbitalFrameRecord,
    ResolvedGenerationConfig, StellarPhysicalConstraints, StellarSampleQuantiles, SystemId,
    sample_class_conditioned_stellar_properties_with_constraints, select_stellar_class,
};
use super::GenerationError;
use super::physical::{ensure_body_values, ensure_positive_finite};
use super::random::{GenerationStage, rng_for};
use super::spin::{SpinStages, generate_spin};

type StarGeneration = (
    Vec<OrbitalFrameRecord>,
    Vec<BodyRecord>,
    Option<OrbitalFrameId>,
);

fn star_path(index: u8) -> BodyPath {
    if index == 0 {
        BodyPath::Star
    } else {
        BodyPath::StarCompanion { index }
    }
}

fn star_id(system: SystemId, index: u8) -> BodyId {
    if index == 0 {
        BodyId::star(system)
    } else {
        BodyId::star_companion(system, index)
    }
}

pub(super) fn generate_stars(
    seed: u64,
    system_id: SystemId,
    star_count: u8,
    settings: &ResolvedGenerationConfig,
) -> Result<StarGeneration, GenerationError> {
    if let Some(fixture) = settings.star_like_object_fixture {
        let body = super::star_like_objects::generate_fixture_body(seed, system_id, fixture)?;
        return Ok((Vec::new(), vec![body], None));
    }

    let selected_kind = if star_count == 1 {
        let mut kind_rng = rng_for(seed, BodyPath::Star, GenerationStage::StarLikeObjectKind);
        select_single_center_kind(settings.star_like_object_weights, kind_rng.random())
    } else {
        BodyKind::Star
    };
    if selected_kind != BodyKind::Star {
        let body = super::star_like_objects::generate_population_body(
            seed,
            system_id,
            selected_kind,
            settings,
        )?;
        return Ok((Vec::new(), vec![body], None));
    }

    let mut stars = Vec::with_capacity(usize::from(star_count));
    for index in 0..star_count {
        let path = star_path(index);
        let constraints = StellarPhysicalConstraints {
            mass_kg: settings.star_mass_kg.map(|range| (range.min, range.max)),
            radius_multiplier: settings
                .star_radius_multiplier
                .map(|range| (range.min, range.max)),
            luminosity_multiplier: settings
                .star_luminosity_multiplier
                .map(|range| (range.min, range.max)),
        };
        let mut class_rng = rng_for(seed, path, GenerationStage::StarPopulationClass);
        let classification = select_stellar_class(
            settings.stellar_population.weights,
            constraints,
            class_rng.random(),
            class_rng.random(),
        )
        .map_err(GenerationError::StellarPopulation)?;
        let mut physical_rng = rng_for(seed, path, GenerationStage::StarPopulationPhysical);
        let properties = sample_class_conditioned_stellar_properties_with_constraints(
            classification,
            StellarSampleQuantiles::new(
                physical_rng.random(),
                physical_rng.random(),
                physical_rng.random(),
            ),
            constraints,
        )
        .map_err(GenerationError::StellarPopulation)?;
        let mass_kg = properties.mass_kg;
        let radius_m = properties.radius_m;
        let luminosity_w = properties.luminosity_w;
        ensure_positive_finite("star radius", radius_m)?;
        ensure_positive_finite("stellar luminosity", luminosity_w)?;
        ensure_body_values(mass_kg, radius_m)?;
        let spin = generate_spin(
            seed,
            path,
            SpinStages {
                period: GenerationStage::StarSpinPeriod,
                pole: GenerationStage::StarSpinPole,
                phase: GenerationStage::StarSpinPhase,
            },
            settings.star_spin_period_s,
            settings.body_spin_tilt_rad,
            0.02,
        );
        let id = star_id(system_id, index);
        stars.push(BodyRecord {
            id,
            name: id.to_string(),
            parent: None,
            parent_frame: None,
            kind: BodyKind::Star,
            mass_kg,
            radius_m,
            luminosity_w: Some(luminosity_w),
            luminosity_is_override: false,
            radius_is_override: false,
            mass_is_override: false,
            spin,
            spin_is_override: false,
            accretion_disk: None,
            orbit: None,
            orbit_is_override: false,
            minor_body_shape: None,
            minor_moon_properties: None,
            ring_generation: None,
            major_moon_population: None,
        });
    }
    let total_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
    ensure_positive_finite("total stellar mass", total_mass_kg)?;
    if star_count == 1 {
        return Ok((Vec::new(), stars, None));
    }

    let root_id = OrbitalFrameId {
        system: system_id,
        index: 0,
    };
    let mut frames = vec![OrbitalFrameRecord {
        id: root_id,
        parent_frame: None,
        mass_kg: total_mass_kg,
        relative_orbit: None,
        relative_orbit_is_override: false,
        orbit: None,
        orbit_is_override: false,
    }];
    if star_count == 2 {
        let relative = super::stellar_orbits::generate_pair_orbit(
            seed,
            root_id.index,
            settings,
            false,
            total_mass_kg,
            stars[0].radius_m + stars[1].radius_m,
        )?;
        let (first, remainder) = stars.split_at_mut(1);
        assign_pair_components(&mut first[0], &mut remainder[0], root_id, relative)?;
        frames[0].relative_orbit = Some(relative);
        return Ok((frames, stars, Some(root_id)));
    }

    let inner_mass_kg = stars[0].mass_kg + stars[1].mass_kg;
    let inner_id = OrbitalFrameId {
        system: system_id,
        index: 1,
    };
    let (inner_relative, outer_relative) =
        super::stellar_orbits::generate_stable_hierarchical_orbits(
            seed,
            inner_id.index,
            root_id.index,
            settings,
            inner_mass_kg,
            stars[2].mass_kg,
            stars[0].radius_m + stars[1].radius_m,
        )?;
    let (inner_orbit, tertiary_orbit) =
        split_pair_orbit(outer_relative, inner_mass_kg, stars[2].mass_kg, false)?;
    frames.push(OrbitalFrameRecord {
        id: inner_id,
        parent_frame: Some(root_id),
        mass_kg: inner_mass_kg,
        relative_orbit: None,
        relative_orbit_is_override: false,
        orbit: Some(inner_orbit),
        orbit_is_override: false,
    });
    frames[0].relative_orbit = Some(outer_relative);
    stars[2].parent_frame = Some(root_id);
    stars[2].orbit = Some(tertiary_orbit);

    let (first, remainder) = stars.split_at_mut(1);
    assign_pair_components(&mut first[0], &mut remainder[0], inner_id, inner_relative)?;
    frames[1].relative_orbit = Some(inner_relative);
    Ok((frames, stars, Some(inner_id)))
}

fn select_single_center_kind(
    weights: super::super::model::StarLikeObjectWeights,
    quantile: f64,
) -> BodyKind {
    let draw = quantile.clamp(0.0, 1.0);
    let cumulative = [
        (weights.star, BodyKind::Star),
        (weights.brown_dwarf, BodyKind::BrownDwarf),
        (weights.white_dwarf, BodyKind::WhiteDwarf),
        (weights.neutron_star, BodyKind::NeutronStar),
        (weights.black_hole, BodyKind::BlackHole),
    ];
    let mut boundary = 0.0;
    let mut fallback = BodyKind::Star;
    for (weight, kind) in cumulative {
        if weight <= 0.0 {
            continue;
        }
        fallback = kind;
        boundary += weight;
        if draw < boundary {
            return kind;
        }
    }
    fallback
}

fn assign_pair_components(
    first: &mut BodyRecord,
    second: &mut BodyRecord,
    frame_id: OrbitalFrameId,
    relative: OrbitElements,
) -> Result<(), GenerationError> {
    let (first_orbit, second_orbit) =
        split_pair_orbit(relative, first.mass_kg, second.mass_kg, false)?;
    first.parent_frame = Some(frame_id);
    first.orbit = Some(first_orbit);
    second.parent_frame = Some(frame_id);
    second.orbit = Some(second_orbit);
    Ok(())
}

fn split_pair_orbit(
    relative: OrbitElements,
    first_mass_kg: f64,
    second_mass_kg: f64,
    first_positive: bool,
) -> Result<(OrbitElements, OrbitElements), GenerationError> {
    let total_mass_kg = first_mass_kg + second_mass_kg;
    let mean_motion_rad_s = relative.mean_motion_for_total_mass(total_mass_kg);
    if !mean_motion_rad_s.is_finite()
        || !(MIN_AUTHORED_ORBITAL_RATE_RAD_S..=MAX_AUTHORED_ORBITAL_RATE_RAD_S)
            .contains(&mean_motion_rad_s)
    {
        return Err(GenerationError::InvalidDerivedValue(
            "barycentric orbital mean motion",
        ));
    }
    let mut first = relative;
    first.semi_major_axis_m = relative.semi_major_axis_m * second_mass_kg / total_mass_kg;
    first.argument_of_periapsis_rad += if first_positive {
        0.0
    } else {
        std::f64::consts::PI
    };
    first.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    let mut second = relative;
    second.semi_major_axis_m = relative.semi_major_axis_m * first_mass_kg / total_mass_kg;
    second.argument_of_periapsis_rad += if first_positive {
        std::f64::consts::PI
    } else {
        0.0
    };
    second.mean_motion_override_rad_s = Some(mean_motion_rad_s);
    Ok((first, second))
}
