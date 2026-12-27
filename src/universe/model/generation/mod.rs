mod config;
mod major_moons;
mod orbit_settings;
mod profiles;
mod resolve;
mod resolve_orbits;
mod stellar_population;
mod stellar_population_weights;
mod validation;

pub use config::{
    CountRange, GasGiantAppearanceSettings, GenerationConfig, GenerationConfigError,
    GenerationOverrides, GenerationProfileWeights, MinorMoonGenerationSettings,
    ResolvedGenerationConfig, StarLikeObjectFixture, ValueRange,
};
pub use major_moons::MajorMoonGenerationSettings;
pub use orbit_settings::{PlanetaryOrbitGenerationSettings, StellarOrbitGenerationSettings};
pub(crate) use stellar_population::select_stellar_class;
pub use stellar_population_weights::{StellarPopulationSettings, StellarPopulationWeights};
