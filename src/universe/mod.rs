mod ecs;
mod generation;
mod model;
mod orbit;
mod summary;
mod time;

pub use ecs::{GeneratedSystemMetadata, InstallError, install_generated_system};
pub use generation::{GenerationError, generate_system};
pub use model::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyPath, BodyRecord, CountRange, EARTH_MASS_KG,
    EARTH_RADIUS_M, GENERATION_VERSION, GRAVITATIONAL_CONSTANT, GeneratedSystem, GenerationConfig,
    GenerationConfigError, MAX_MOONS_PER_PLANET, MAX_MOONS_PER_SYSTEM, MAX_PLANETS,
    MIN_PLANET_SPACING_RATIO, MOON_SPACING_RATIO, OrbitElements, SOLAR_MASS_KG, SOLAR_RADIUS_M,
    SystemId, ValueRange,
};
pub use orbit::{
    OrbitEvaluationError, OrbitalPosition, SystemBodyPosition, SystemPositionError,
    evaluate_system_positions,
};
pub use summary::format_system_summary;
pub use time::{DEFAULT_SANDBOX_TIME_SCALE, SandboxClock, SandboxClockError};
