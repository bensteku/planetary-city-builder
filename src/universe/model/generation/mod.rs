mod config;
mod major_moons;
mod orbit_settings;
mod profiles;
mod resolve;
mod resolve_orbits;
mod star_like_settings;
mod stellar_population;
mod stellar_population_weights;
mod validation;

pub use config::{
    CountRange, GasGiantAppearanceSettings, GenerationConfig, GenerationConfigError,
    GenerationOverrides, GenerationProfileWeights, MinorMoonGenerationSettings, NameDrawPolicy,
    ResolvedGenerationConfig, StarLikeObjectFixture, ValueRange,
};
pub use major_moons::MajorMoonGenerationSettings;
pub use orbit_settings::{PlanetaryOrbitGenerationSettings, StellarOrbitGenerationSettings};
pub use star_like_settings::{AccretionDiskGenerationSettings, StarLikeObjectWeights};
pub(crate) use stellar_population::select_stellar_class;
pub use stellar_population_weights::{StellarPopulationSettings, StellarPopulationWeights};
