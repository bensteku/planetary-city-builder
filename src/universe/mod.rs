mod ecs;
mod generation;
mod global;
mod habitability_runtime;
mod model;
mod naming;
mod orbit;
mod snapshot;
mod summary;
mod time;

pub use ecs::{
    GeneratedSystemMetadata, InstallError, install_generated_system, install_global_system,
};
pub use generation::{
    GenerationError, GenerationProgress, GenerationStage, GenerationStageStatus,
    HabitabilityScreenGenerationError, generate_system, generate_system_with_name_catalog,
    generate_system_with_name_catalog_and_progress, generate_system_with_progress,
};
pub use global::{
    DEFAULT_GLOBAL_SYSTEM_COUNT, GLOBAL_UNIVERSE_GENERATOR_VERSION, GlobalCatalogGenerationError,
    GlobalCatalogResourceEstimate, GlobalSystemRecord, GlobalUniverse, GlobalUniverseError,
    GlobalUniverseGenerationError, GlobalUniverseSettings, MAX_GLOBAL_GENERATION_WORK_UNITS,
    MAX_GLOBAL_RETAINED_RECORD_BYTES, MAX_GLOBAL_SYSTEM_COUNT, MAX_SYSTEM_POSITION_PLANE_TILT_RAD,
    PlayableRegionPlacement, SYSTEM_POSITION_DISTRIBUTION_VERSION,
    SYSTEM_POSITION_LONG_AXIS_STARFIELD_XYZ, SYSTEM_POSITION_SEMI_AXIS_FACTORS, SystemLocalization,
    SystemLocalizationError, generate_global_system_catalog,
    generate_global_system_catalog_with_name_catalog, generate_global_system_record,
    generate_global_system_record_with_name_catalog, generate_global_universe,
    generate_global_universe_with_name_catalog, system_position_distribution_rotation,
};
pub use habitability_runtime::{HabitabilityScreenFreshness, HabitabilityScreenRuntime};
pub use model::{
    ASTRONOMICAL_UNIT_M, AccretionDiskGenerationSettings, AccretionDiskSource, AccretionDiskState,
    BodyId, BodyKind, BodyPath, BodyRecord, CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION,
    CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT, CountRange, DEFAULT_RING_SYSTEM_PROBABILITY,
    EARTH_MASS_KG, EARTH_RADIUS_M, GENERATION_VERSION, GRAVITATIONAL_CONSTANT,
    GasGiantAppearanceSettings, GeneratedSystem, GenerationConfig, GenerationConfigError,
    GenerationOverrides, GenerationProfileWeights, HABITABILITY_SCREEN_ALGORITHM_VERSION,
    HabitabilityCell, HabitabilityScreen, HabitabilityScreenSettings,
    HabitabilityScreenSettingsError, LuminosityClass, MAX_AUTHORED_ORBITAL_RATE_RAD_S,
    MAX_BODY_MASS_KG, MAX_BODY_RADIUS_M, MAX_HABITABILITY_CELLS_PER_SIDE,
    MAX_MINOR_MOON_DENSITY_KG_M3, MAX_MINOR_MOON_RADIUS_M, MAX_MINOR_MOONS_PER_PLANET,
    MAX_MOONS_PER_PLANET, MAX_MOONS_PER_SYSTEM, MAX_ORBIT_SEMI_MAJOR_AXIS_M, MAX_PLANETS,
    MAX_RING_GAPS, MAX_SPIN_RATE_RAD_S, MAX_STARS, MAX_STELLAR_PHASE_SAMPLES,
    MIN_AUTHORED_ORBITAL_RATE_RAD_S, MIN_BODY_RADIUS_M, MIN_HABITABILITY_CELLS_PER_SIDE,
    MIN_MINOR_MOON_DENSITY_KG_M3, MIN_MINOR_MOON_RADIUS_M, MIN_ORBIT_SEMI_MAJOR_AXIS_M,
    MIN_PLANET_SPACING_RATIO, MIN_STELLAR_PHASE_SAMPLES, MINOR_BODY_SHAPE_GENERATOR_VERSION,
    MOON_SPACING_RATIO, MajorMoonGenerationSettings, MajorMoonPopulationOutcome,
    MinorBodyShapeDescriptor, MinorMoonGenerationSettings, MinorMoonMaterial, MinorMoonOrbitClass,
    MinorMoonProperties, NameDrawPolicy, OrbitElements, OrbitalFamilyId, OrbitalFamilyKind,
    OrbitalFamilyScreen, OrbitalFrameId, OrbitalFrameRecord, PlanetHabitabilityAssessment,
    PlanetaryOrbitGenerationSettings, RING_PROFILE_VERSION, ResolvedGenerationConfig, RingGap,
    RingGenerationOutcome, RingMaterial, RingSystemProfile, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG,
    SOLAR_RADIUS_M, SPEED_OF_LIGHT_M_S, STELLAR_REFERENCE_DATA_VERSION, SpectralClass,
    SpectralSubtype, SpectralType, SpinState, StarLikeObjectFixture, StarLikeObjectWeights,
    StellarClassification, StellarClassificationError, StellarOrbitGenerationSettings,
    StellarPhysicalConstraints, StellarPhysicalProperties, StellarPopulationError,
    StellarPopulationSettings, StellarPopulationWeights, StellarSampleQuantiles, SystemId,
    ValueRange, approximate_stellar_classification, black_hole_event_horizon_radius_m,
    effective_temperature_k, sample_class_conditioned_stellar_properties,
    sample_class_conditioned_stellar_properties_with_constraints,
    validate_class_conditioned_stellar_properties,
};
pub use naming::{
    EligibleNameEntry, EligibleNameList, NAME_LIST_SCHEMA_VERSION, NameConditionError, NameEntry,
    NameList, NameListCatalog, NameListError, NameListSection, NameObjectKind, NameScope,
    NameTarget, NameWeightModifier, parse_name_list_json,
};
pub use orbit::{
    OrbitEvaluationError, OrbitalPosition, SystemBodyPosition, SystemFramePosition,
    SystemPositionError, evaluate_system_positions, evaluate_system_positions_with_frames,
};
pub use snapshot::{
    GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION, GeneratedSystemSnapshot, GeneratedSystemSnapshotError,
};
pub use summary::format_system_summary;
pub use time::{DEFAULT_SANDBOX_TIME_SCALE, SandboxClock, SandboxClockError};
