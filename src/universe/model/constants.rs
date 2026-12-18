pub const GENERATION_VERSION: u32 = 12;
pub const DEFAULT_RING_SYSTEM_PROBABILITY: f64 = 0.35;
pub const MINOR_BODY_SHAPE_GENERATOR_VERSION: u32 = 2;

pub const ASTRONOMICAL_UNIT_M: f64 = 149_597_870_700.0;
pub const SOLAR_MASS_KG: f64 = 1.988_47e30;
pub const SOLAR_RADIUS_M: f64 = 6.957e8;
pub const EARTH_MASS_KG: f64 = 5.972_2e24;
pub const EARTH_RADIUS_M: f64 = 6.371e6;
pub const GRAVITATIONAL_CONSTANT: f64 = 6.674_30e-11;
pub const SOLAR_LUMINOSITY_W: f64 = 3.828e26;

/// Deliberately broad numerical limits; astronomical plausibility is left to generation profiles.
pub const MAX_BODY_MASS_KG: f64 = 1.0e100;
pub const MAX_BODY_RADIUS_M: f64 = 1.0e29;
pub const MIN_BODY_RADIUS_M: f64 = 1.0e-20;
pub const MIN_ORBIT_SEMI_MAJOR_AXIS_M: f64 = 1.0e-6;
pub const MAX_ORBIT_SEMI_MAJOR_AXIS_M: f64 = 1.0e40;
pub const MIN_AUTHORED_ORBITAL_RATE_RAD_S: f64 = 1.0e-20;
pub const MAX_AUTHORED_ORBITAL_RATE_RAD_S: f64 = 1.0e12;
pub const MAX_SPIN_RATE_RAD_S: f64 = 1.0e12;
pub(super) const MAX_GENERATED_STAR_MASS_KG: f64 = 1.0e50;
pub(super) const MAX_GENERATED_DENSITY_KG_M3: f64 = 1.0e12;

pub const MAX_PLANETS: u8 = 12;
pub const MAX_STARS: u8 = 3;
pub const MAX_MOONS_PER_PLANET: u8 = 4;
pub const MAX_MOONS_PER_SYSTEM: u8 = 16;
pub const MAX_MINOR_MOONS_PER_PLANET: u8 = 8;
/// Reserved ID slot for the optional generated ring-crossing wake fixture.
pub const RING_CROSSING_MINOR_MOON_INDEX: u16 = MAX_MINOR_MOONS_PER_PLANET as u16;
/// Reserved ID slot for the optional coplanar, ring-embedded wake fixture.
pub const RING_EMBEDDED_MINOR_MOON_INDEX: u16 = MAX_MINOR_MOONS_PER_PLANET as u16 + 1;
/// Reserved ID slot for the optional coplanar, eccentric fast-encounter wake fixture.
pub const RING_FAST_ENCOUNTER_MINOR_MOON_INDEX: u16 = MAX_MINOR_MOONS_PER_PLANET as u16 + 2;
/// Reserved ID slot for the optional coplanar, retrograde wake fixture.
pub const RING_RETROGRADE_MINOR_MOON_INDEX: u16 = MAX_MINOR_MOONS_PER_PLANET as u16 + 3;
pub const MIN_MINOR_MOON_RADIUS_M: f64 = 1_000.0;
pub const MAX_MINOR_MOON_RADIUS_M: f64 = 100_000.0;
pub const MIN_MINOR_MOON_DENSITY_KG_M3: f64 = 300.0;
pub const MAX_MINOR_MOON_DENSITY_KG_M3: f64 = 10_000.0;
pub const MIN_PLANET_SPACING_RATIO: f64 = 1.30;
pub const MOON_SPACING_RATIO: f64 = 1.25;
