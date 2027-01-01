use super::super::model::{
    BodyPath, BodyRecord, GENERATION_VERSION, GeneratedSystem, GenerationConfig,
    HABITABILITY_SCREEN_ALGORITHM_VERSION, HabitabilityScreen, OrbitalFrameRecord,
    PlanetHabitabilityAssessment, ResolvedGenerationConfig, SystemId,
};
use super::super::naming::{NameConditionError, NameListCatalog, assign_generated_names};
use super::{
    GenerationError, GenerationProgress, GenerationStage, GenerationStageStatus,
    habitability_screen, minor_moons, moons, physical, planets, random, rings, stars, validation,
};

/// Generate a canonical analytic star system without creating a window or GPU device.
pub fn generate_system(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
) -> Result<GeneratedSystem, GenerationError> {
    generate_system_with_catalog_and_progress(id, seed, config, None, |_| {})
}

/// Generate a canonical system and assign names from the supplied validated catalog.
pub fn generate_system_with_name_catalog(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
    catalog: &NameListCatalog,
) -> Result<GeneratedSystem, GenerationError> {
    generate_system_with_catalog_and_progress(id, seed, config, Some(catalog), |_| {})
}

/// Generate a canonical system and report structured progress at stage boundaries.
///
/// The callback runs synchronously on the generation thread and should return promptly.
/// A caller can relay these events to a UI or channel without coupling the generator to
/// a presentation framework.
pub fn generate_system_with_progress(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
    report_progress: impl FnMut(GenerationProgress),
) -> Result<GeneratedSystem, GenerationError> {
    generate_system_with_catalog_and_progress(id, seed, config, None, report_progress)
}

/// Generate a canonical system with naming from the supplied catalog and report stage progress.
pub fn generate_system_with_name_catalog_and_progress(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
    catalog: &NameListCatalog,
    report_progress: impl FnMut(GenerationProgress),
) -> Result<GeneratedSystem, GenerationError> {
    generate_system_with_catalog_and_progress(id, seed, config, Some(catalog), report_progress)
}

fn generate_system_with_catalog_and_progress(
    id: SystemId,
    seed: u64,
    config: &GenerationConfig,
    catalog: Option<&NameListCatalog>,
    mut report_progress: impl FnMut(GenerationProgress),
) -> Result<GeneratedSystem, GenerationError> {
    let settings = run_stage(
        &mut report_progress,
        GenerationStage::ResolveConfiguration,
        || config.resolve(),
    )?;

    let (frames, stars, planet_parent_frame, star_count) =
        run_stage(&mut report_progress, GenerationStage::GenerateStars, || {
            let mut star_count_rng =
                random::rng_for(seed, BodyPath::Star, random::GenerationStage::StarCount);
            let star_count = random::sample_profiled_count(
                &mut star_count_rng,
                settings.star_count,
                settings.star_count_probabilities,
            );
            let (frames, stars, planet_parent_frame) =
                stars::generate_stars(seed, id, star_count, &settings)?;
            let star_mass_kg = stars.iter().map(|star| star.mass_kg).sum::<f64>();
            physical::ensure_positive_finite("total stellar mass", star_mass_kg)?;
            Ok::<_, GenerationError>((frames, stars, planet_parent_frame, star_count))
        })?;

    let family_screens = run_stage(
        &mut report_progress,
        GenerationStage::EvaluateOrbitalFamilies,
        || habitability_screen::evaluate_orbital_family_screens(&stars, &frames, &settings),
    )?;
    let generated_planets = run_stage(
        &mut report_progress,
        GenerationStage::GeneratePlanets,
        || {
            planets::generate_planets(
                seed,
                id,
                star_count,
                &stars,
                &frames,
                planet_parent_frame,
                &settings,
            )
        },
    )?;
    let planet_assessments = run_stage(
        &mut report_progress,
        GenerationStage::AssessPlanetHabitability,
        || {
            habitability_screen::assess_generated_planets(
                &generated_planets,
                &family_screens,
                &stars,
                &settings,
            )
        },
    )?;

    let mut planets = generated_planets;
    run_stage(&mut report_progress, GenerationStage::GenerateRings, || {
        rings::generate_ring_systems(seed, &mut planets, &stars, &frames, &settings)
    })?;
    let moon_plan = run_stage(
        &mut report_progress,
        GenerationStage::PlanMajorMoons,
        || moons::plan_moons(seed, &planets, &stars, &frames, &settings),
    )?;
    let mut bodies = run_stage(
        &mut report_progress,
        GenerationStage::AssembleMajorMoons,
        || {
            let mut bodies = Vec::with_capacity(
                stars.len() + planets.len() + usize::from(moon_plan.total_count),
            );
            bodies.extend(stars.iter().cloned());
            moons::append_planets_and_moons(seed, id, planets, moon_plan, &settings, &mut bodies)?;
            Ok::<_, GenerationError>(bodies)
        },
    )?;
    run_stage(
        &mut report_progress,
        GenerationStage::GenerateMinorMoons,
        || minor_moons::append_minor_moons(seed, id, &stars, &frames, &settings, &mut bodies),
    )?;
    run_stage(
        &mut report_progress,
        GenerationStage::ValidateSystem,
        || validation::validate_generated_bodies(&bodies, &frames),
    )?;

    let mut system_name = id.to_string();
    run_stage(&mut report_progress, GenerationStage::AssignNames, || {
        if let Some(catalog) = catalog {
            assign_generated_names(
                id,
                seed,
                &mut system_name,
                &mut bodies,
                catalog,
                config.name_draw_policy,
            )?;
        }
        Ok::<_, NameConditionError>(())
    })?;

    run_stage(
        &mut report_progress,
        GenerationStage::FinalizeSystem,
        || {
            let habitability_screen = HabitabilityScreen {
                algorithm_version: HABITABILITY_SCREEN_ALGORITHM_VERSION,
                settings: settings.habitability_screen,
                families: family_screens,
                planet_assessments,
            };

            Ok::<_, GenerationError>(GeneratedSystem {
                id,
                name: system_name,
                seed,
                generator_version: GENERATION_VERSION,
                config: GenerationConfig {
                    star_like_object_fixture: settings.star_like_object_fixture,
                    star_like_object_weights: settings.star_like_object_weights,
                    accretion_disks: settings.accretion_disks,
                    profile_weights: settings.profile_weights,
                    stellar_population: settings.stellar_population,
                    overrides: config.overrides,
                    gas_giant_appearance: settings.gas_giant_appearance,
                    minor_moons: settings.minor_moons,
                    habitability_screen: settings.habitability_screen,
                    name_draw_policy: config.name_draw_policy,
                },
                resolved_config: settings,
                frames,
                habitability_screen,
                bodies,
            })
        },
    )
}

fn run_stage<T, E>(
    report_progress: &mut impl FnMut(GenerationProgress),
    stage: GenerationStage,
    operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, GenerationError>
where
    E: Into<GenerationError>,
{
    report_progress(GenerationProgress::new(
        stage,
        GenerationStageStatus::Started,
    ));
    match operation() {
        Ok(value) => {
            report_progress(GenerationProgress::new(
                stage,
                GenerationStageStatus::Completed,
            ));
            Ok(value)
        }
        Err(error) => {
            report_progress(GenerationProgress::new(
                stage,
                GenerationStageStatus::Failed,
            ));
            Err(error.into())
        }
    }
}

pub(crate) fn rebuild_habitability_screen(
    stars: &[BodyRecord],
    planets: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    settings: &ResolvedGenerationConfig,
) -> Result<HabitabilityScreen, GenerationError> {
    let families = habitability_screen::evaluate_orbital_family_screens(stars, frames, settings)?;
    let planet_assessments =
        habitability_screen::assess_generated_planets(planets, &families, stars, settings)?;
    Ok(HabitabilityScreen {
        algorithm_version: HABITABILITY_SCREEN_ALGORITHM_VERSION,
        settings: settings.habitability_screen,
        families,
        planet_assessments,
    })
}

pub(crate) fn assess_habitability_planets(
    stars: &[BodyRecord],
    planets: &[BodyRecord],
    screen: &HabitabilityScreen,
    settings: &ResolvedGenerationConfig,
) -> Result<Vec<PlanetHabitabilityAssessment>, GenerationError> {
    Ok(habitability_screen::assess_generated_planets(
        planets,
        &screen.families,
        stars,
        settings,
    )?)
}
