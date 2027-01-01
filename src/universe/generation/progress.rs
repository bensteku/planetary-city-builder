/// A stable named part of the system generation pipeline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationStage {
    /// Validate and resolve generation settings.
    ResolveConfiguration,
    /// Generate stars, their orbital frames, and total stellar mass.
    GenerateStars,
    /// Evaluate stable orbital families and their habitability grids.
    EvaluateOrbitalFamilies,
    /// Generate planet records and their orbital architecture.
    GeneratePlanets,
    /// Assess generated planet orbits against the family grids.
    AssessPlanetHabitability,
    /// Generate ring systems for eligible gas giants.
    GenerateRings,
    /// Plan stable major-moon populations.
    PlanMajorMoons,
    /// Assemble planet and major-moon records.
    AssembleMajorMoons,
    /// Generate minor-moon populations.
    GenerateMinorMoons,
    /// Validate the complete body and frame records.
    ValidateSystem,
    /// Assign eligible names to the system and its bodies.
    AssignNames,
    /// Assemble the final generated-system value and metadata.
    FinalizeSystem,
}

impl GenerationStage {
    /// All stages in their execution order.
    pub const ALL: [Self; 12] = [
        Self::ResolveConfiguration,
        Self::GenerateStars,
        Self::EvaluateOrbitalFamilies,
        Self::GeneratePlanets,
        Self::AssessPlanetHabitability,
        Self::GenerateRings,
        Self::PlanMajorMoons,
        Self::AssembleMajorMoons,
        Self::GenerateMinorMoons,
        Self::ValidateSystem,
        Self::AssignNames,
        Self::FinalizeSystem,
    ];

    /// Stable machine-readable stage identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ResolveConfiguration => "resolve_configuration",
            Self::GenerateStars => "generate_stars",
            Self::EvaluateOrbitalFamilies => "evaluate_orbital_families",
            Self::GeneratePlanets => "generate_planets",
            Self::AssessPlanetHabitability => "assess_planet_habitability",
            Self::GenerateRings => "generate_rings",
            Self::PlanMajorMoons => "plan_major_moons",
            Self::AssembleMajorMoons => "assemble_major_moons",
            Self::GenerateMinorMoons => "generate_minor_moons",
            Self::ValidateSystem => "validate_system",
            Self::AssignNames => "assign_names",
            Self::FinalizeSystem => "finalize_system",
        }
    }

    /// Short display label suitable for a loading screen.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ResolveConfiguration => "Resolve generation settings",
            Self::GenerateStars => "Generate stars and orbital frames",
            Self::EvaluateOrbitalFamilies => "Evaluate stable orbital families",
            Self::GeneratePlanets => "Generate planets",
            Self::AssessPlanetHabitability => "Assess generated planet orbits",
            Self::GenerateRings => "Generate ring systems",
            Self::PlanMajorMoons => "Plan major-moon populations",
            Self::AssembleMajorMoons => "Build planets and major moons",
            Self::GenerateMinorMoons => "Generate minor-moon populations",
            Self::ValidateSystem => "Validate generated system",
            Self::AssignNames => "Assign system and body names",
            Self::FinalizeSystem => "Finalize generated system",
        }
    }

    const fn index(self) -> u8 {
        match self {
            Self::ResolveConfiguration => 1,
            Self::GenerateStars => 2,
            Self::EvaluateOrbitalFamilies => 3,
            Self::GeneratePlanets => 4,
            Self::AssessPlanetHabitability => 5,
            Self::GenerateRings => 6,
            Self::PlanMajorMoons => 7,
            Self::AssembleMajorMoons => 8,
            Self::GenerateMinorMoons => 9,
            Self::ValidateSystem => 10,
            Self::AssignNames => 11,
            Self::FinalizeSystem => 12,
        }
    }
}

/// Whether a generation stage has started, completed, or failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GenerationStageStatus {
    /// The stage is now running.
    Started,
    /// The stage completed successfully.
    Completed,
    /// The stage returned a generation error.
    Failed,
}

impl GenerationStageStatus {
    /// Stable machine-readable status identifier.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

/// A stage-boundary update emitted by [`super::generate_system_with_progress`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GenerationProgress {
    /// Stage identifier and user-facing label source.
    pub stage: GenerationStage,
    /// Stage transition represented by this event.
    pub status: GenerationStageStatus,
    /// One-based position of `stage` in the generation pipeline.
    pub stage_index: u8,
    /// Number of successfully completed stages at this transition.
    pub completed_stages: u8,
    /// Total number of stages in the current pipeline.
    pub total_stages: u8,
}

impl GenerationProgress {
    pub(super) const fn new(stage: GenerationStage, status: GenerationStageStatus) -> Self {
        let stage_index = stage.index();
        let completed_stages = match status {
            GenerationStageStatus::Completed => stage_index,
            GenerationStageStatus::Started | GenerationStageStatus::Failed => stage_index - 1,
        };
        Self {
            stage,
            status,
            stage_index,
            completed_stages,
            total_stages: GenerationStage::ALL.len() as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{CountRange, GenerationConfig, SystemId};

    #[test]
    fn generation_reports_ordered_stage_start_and_completion_events() {
        let mut config = GenerationConfig::default();
        config.overrides.star_count = Some(CountRange::new(1, 1));
        config.overrides.planet_count = Some(CountRange::new(1, 1));
        config.minor_moons.count_per_planet = CountRange::new(0, 0);

        let mut events = Vec::new();
        super::super::generate_system_with_progress(SystemId(8001), 81, &config, |event| {
            events.push(event);
        })
        .expect("constrained system should generate");

        assert_eq!(events.len(), GenerationStage::ALL.len() * 2);
        for (index, pair) in events.chunks(2).enumerate() {
            assert_eq!(pair[0].status, GenerationStageStatus::Started);
            assert_eq!(pair[1].status, GenerationStageStatus::Completed);
            assert_eq!(pair[0].stage, GenerationStage::ALL[index]);
            assert_eq!(pair[1].stage, GenerationStage::ALL[index]);
            assert_eq!(pair[0].stage_index, index as u8 + 1);
            assert_eq!(pair[0].completed_stages, index as u8);
            assert_eq!(pair[1].completed_stages, index as u8 + 1);
            assert_eq!(pair[0].total_stages, GenerationStage::ALL.len() as u8);
        }
    }

    #[test]
    fn failed_generation_stage_reports_failure_without_advancing_progress() {
        let mut config = GenerationConfig::default();
        config.profile_weights.solar_like = 0.0;
        config.profile_weights.compact_rocky = 0.0;
        config.profile_weights.giant_rich = 0.0;
        config.profile_weights.multiple_star = 0.0;

        let mut events = Vec::new();
        assert!(
            super::super::generate_system_with_progress(SystemId(8002), 82, &config, |event| {
                events.push(event)
            },)
            .is_err()
        );

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].stage, GenerationStage::ResolveConfiguration);
        assert_eq!(events[0].status, GenerationStageStatus::Started);
        assert_eq!(events[1].status, GenerationStageStatus::Failed);
        assert_eq!(events[1].completed_stages, 0);
    }
}
