mod celestial;
mod constants;
mod generated;
mod generation;
mod habitability;
mod identity;
mod major_moon;
mod minor_moon;
mod rings;
mod stellar_classification;
mod stellar_population;
mod stellar_reference;

pub use celestial::{
    AccretionDiskSource, AccretionDiskState, BodyKind, BodyRecord, MinorBodyShapeDescriptor,
    OrbitElements, OrbitalFrameRecord, SpinState,
};
pub use constants::*;
pub use generated::GeneratedSystem;
pub(crate) use generation::select_stellar_class;
pub use generation::{
    AccretionDiskGenerationSettings, CountRange, GasGiantAppearanceSettings, GenerationConfig,
    GenerationConfigError, GenerationOverrides, GenerationProfileWeights,
    MajorMoonGenerationSettings, MinorMoonGenerationSettings, NameDrawPolicy,
    PlanetaryOrbitGenerationSettings, ResolvedGenerationConfig, StarLikeObjectFixture,
    StarLikeObjectWeights, StellarOrbitGenerationSettings, StellarPopulationSettings,
    StellarPopulationWeights, ValueRange,
};
pub use habitability::{
    CIRCUMSTELLAR_SWEEP_MARGIN_FRACTION, CIRCUMSTELLAR_SWEEP_PHASE_SAMPLES_PER_ORBIT,
    HABITABILITY_SCREEN_ALGORITHM_VERSION, HabitabilityCell, HabitabilityScreen,
    HabitabilityScreenSettings, HabitabilityScreenSettingsError, MAX_HABITABILITY_CELLS_PER_SIDE,
    MAX_STELLAR_PHASE_SAMPLES, MIN_HABITABILITY_CELLS_PER_SIDE, MIN_STELLAR_PHASE_SAMPLES,
    OrbitalFamilyId, OrbitalFamilyKind, OrbitalFamilyScreen, PlanetHabitabilityAssessment,
};
pub use identity::{BodyId, BodyPath, OrbitalFrameId, SystemId};
pub use major_moon::MajorMoonPopulationOutcome;
pub use minor_moon::{MinorMoonMaterial, MinorMoonOrbitClass, MinorMoonProperties};
pub use rings::{
    MAX_RING_GAPS, RING_PROFILE_VERSION, RingGap, RingGenerationOutcome, RingMaterial,
    RingSystemProfile,
};
pub use stellar_classification::{
    LuminosityClass, SpectralClass, SpectralSubtype, SpectralType, StellarClassification,
    StellarClassificationError, approximate_stellar_classification, effective_temperature_k,
};
pub use stellar_population::{
    STELLAR_REFERENCE_DATA_VERSION, StellarPhysicalConstraints, StellarPhysicalProperties,
    StellarPopulationError, StellarSampleQuantiles, sample_class_conditioned_stellar_properties,
    sample_class_conditioned_stellar_properties_with_constraints,
    validate_class_conditioned_stellar_properties,
};
pub(crate) use stellar_population::{class_supports_constraints, dwarf_reference_mass_solar};
