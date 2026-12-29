use serde::{Deserialize, Serialize};
use std::fmt;

mod fixtures;
mod generation;
use fixtures::generate_starfield_fixtures;

pub use fixtures::{StarfieldFixture, StarfieldFixtureId, StarfieldFixtureRepresentation};
pub use generation::{
    GeneratedStarfield, MAX_STARFIELD_SOURCE_COUNT, STARFIELD_GENERATOR_VERSION,
    STARFIELD_POPULATION_FIT_VERSION, StarfieldDistanceRangeM, StarfieldGenerationSettings,
    StarfieldSettingsError, StarfieldSourceId, SyntheticBackgroundStar, generate_starfield,
};

/// Observation-fitted Galactic source density per steradian relative to its all-sky mean.
/// Longitude and latitude inputs are in degrees; this is a visual-population fit, not a physical
/// stellar mass or radiance field.
pub(crate) fn fitted_angular_density_ratio(longitude_deg: f64, latitude_deg: f64) -> f64 {
    generation::fitted_angular_density_ratio(longitude_deg, latitude_deg)
}

/// A point relative to the generated starfield origin, in physical meters (`f64`).
///
/// Axes use a fixed right-handed galactic orientation: +X toward the Galactic center, +Y toward
/// galactic longitude 90 degrees, and +Z toward the north Galactic pole. These coordinates belong
/// to the starfield feature; they are not a position field on `GeneratedSystem`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldPositionM {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl StarfieldPositionM {
    pub const ORIGIN: Self = Self {
        x_m: 0.0,
        y_m: 0.0,
        z_m: 0.0,
    };

    pub const fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_finite(self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn distance_from_origin_m(self) -> Option<f64> {
        let distance_m = self.x_m.hypot(self.y_m).hypot(self.z_m);
        distance_m.is_finite().then_some(distance_m)
    }

    pub fn offset_from(self, origin: Self) -> StarfieldOffsetM {
        StarfieldOffsetM::new(
            self.x_m - origin.x_m,
            self.y_m - origin.y_m,
            self.z_m - origin.z_m,
        )
    }
}

/// A physical displacement in the fixed starfield coordinate orientation, in meters (`f64`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldOffsetM {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl StarfieldOffsetM {
    pub const fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn is_finite(self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn length_m(self) -> Option<f64> {
        let length_m = self.x_m.hypot(self.y_m).hypot(self.z_m);
        length_m.is_finite().then_some(length_m)
    }

    pub fn negated(self) -> Self {
        Self::new(-self.x_m, -self.y_m, -self.z_m)
    }
}

/// Unit quaternion mapping system-local axes into the fixed galactic starfield frame.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldRotation {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl StarfieldRotation {
    pub const IDENTITY: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
        w: 1.0,
    };

    pub fn validate(self) -> Result<(), StarfieldFrameError> {
        let length_squared = self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w;
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.z.is_finite()
            || !self.w.is_finite()
            || !length_squared.is_finite()
            || (length_squared - 1.0).abs() > 1.0e-9
        {
            return Err(StarfieldFrameError::InvalidSystemOrientation);
        }
        Ok(())
    }

    /// Rotate a system-local direction into the fixed starfield coordinate frame.
    pub fn system_to_starfield(self, vector: StarfieldOffsetM) -> Option<StarfieldOffsetM> {
        self.validate().ok()?;
        Some(rotate_quaternion_vector(self, vector))
    }

    /// Rotate a starfield-frame direction into system-local coordinates.
    pub fn starfield_to_system(self, vector: StarfieldOffsetM) -> Option<StarfieldOffsetM> {
        self.validate().ok()?;
        Some(rotate_quaternion_vector(
            Self {
                x: -self.x,
                y: -self.y,
                z: -self.z,
                w: self.w,
            },
            vector,
        ))
    }
}

fn rotate_quaternion_vector(
    rotation: StarfieldRotation,
    vector: StarfieldOffsetM,
) -> StarfieldOffsetM {
    let twice_cross = StarfieldOffsetM::new(
        2.0 * (rotation.y * vector.z_m - rotation.z * vector.y_m),
        2.0 * (rotation.z * vector.x_m - rotation.x * vector.z_m),
        2.0 * (rotation.x * vector.y_m - rotation.y * vector.x_m),
    );
    let second_cross = StarfieldOffsetM::new(
        rotation.y * twice_cross.z_m - rotation.z * twice_cross.y_m,
        rotation.z * twice_cross.x_m - rotation.x * twice_cross.z_m,
        rotation.x * twice_cross.y_m - rotation.y * twice_cross.x_m,
    );
    StarfieldOffsetM::new(
        vector.x_m + rotation.w * twice_cross.x_m + second_cross.x_m,
        vector.y_m + rotation.w * twice_cross.y_m + second_cross.y_m,
        vector.z_m + rotation.w * twice_cross.z_m + second_cross.z_m,
    )
}

/// Save-level placement of the starfield origin relative to Sol.
///
/// The vector points from Sol to the interstellar-region origin. Global generation samples this
/// once from the world seed, using a direction in the galactic plane and a configured distance.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldOriginPlacement {
    pub sol_to_origin_m: StarfieldOffsetM,
}

impl StarfieldOriginPlacement {
    pub fn validate(self) -> Result<(), StarfieldFrameError> {
        if !self.sol_to_origin_m.is_finite() {
            return Err(StarfieldFrameError::NonFiniteOriginPlacement);
        }
        Ok(())
    }

    /// Return Sol's point relative to the generated starfield origin.
    pub fn sol_position_m(self) -> Option<StarfieldPositionM> {
        self.sol_to_origin_m.is_finite().then(|| {
            StarfieldPositionM::new(
                -self.sol_to_origin_m.x_m,
                -self.sol_to_origin_m.y_m,
                -self.sol_to_origin_m.z_m,
            )
        })
    }
}

/// Input position for a starfield view, in physical meters relative to its generated origin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StarfieldViewInput {
    pub observer_position_m: StarfieldPositionM,
    pub system_to_starfield_rotation: StarfieldRotation,
}

impl StarfieldViewInput {
    pub fn validate(self) -> Result<(), StarfieldFrameError> {
        if !self.observer_position_m.is_finite() {
            return Err(StarfieldFrameError::NonFiniteObserverPosition);
        }
        self.system_to_starfield_rotation.validate()
    }

    /// Return a unit source direction in active-system coordinates.
    ///
    /// Subtraction and normalization stay in `f64` meters until after the high-precision observer
    /// offset is calculated. The orientation inverse is applied before the caller narrows it.
    pub fn direction_to(self, source_position_m: StarfieldPositionM) -> Option<StarfieldOffsetM> {
        self.validate().ok()?;
        if !source_position_m.is_finite() {
            return None;
        }
        let offset_m = source_position_m.offset_from(self.observer_position_m);
        let distance_m = offset_m.length_m()?;
        if distance_m <= 0.0 {
            return None;
        }
        let direction = StarfieldOffsetM::new(
            offset_m.x_m / distance_m,
            offset_m.y_m / distance_m,
            offset_m.z_m / distance_m,
        );
        self.system_to_starfield_rotation
            .starfield_to_system(direction)
    }
}

/// Prototype adapter value for the active system's starfield viewpoint.
///
/// Until multi-system positions are introduced, the system is viewed from the starfield origin.
/// Keep this input in the starfield feature rather than adding a general interstellar-position
/// field to generated systems.
pub const STARFIELD_PROTOTYPE_VIEW_INPUT: StarfieldViewInput = StarfieldViewInput {
    observer_position_m: StarfieldPositionM::ORIGIN,
    system_to_starfield_rotation: StarfieldRotation::IDENTITY,
};

/// A spherical playable volume centered on the starfield origin and a minimum gap to background
/// sources. The radius is intentionally an input; it is not a permanent code limit.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SphericalStarfieldBounds {
    pub playable_radius_m: f64,
    pub background_gap_m: f64,
}

impl SphericalStarfieldBounds {
    pub fn validate(self) -> Result<(), StarfieldBoundsError> {
        if !self.playable_radius_m.is_finite() || self.playable_radius_m <= 0.0 {
            return Err(StarfieldBoundsError::InvalidPlayableRadius);
        }
        if !self.background_gap_m.is_finite() || self.background_gap_m <= 0.0 {
            return Err(StarfieldBoundsError::InvalidBackgroundGap);
        }
        if !(self.playable_radius_m + self.background_gap_m).is_finite() {
            return Err(StarfieldBoundsError::BackgroundBoundaryOverflow);
        }
        Ok(())
    }

    pub fn minimum_background_radius_m(self) -> Result<f64, StarfieldBoundsError> {
        self.validate()?;
        Ok(self.playable_radius_m + self.background_gap_m)
    }

    pub fn contains_playable_position(self, position: StarfieldPositionM) -> bool {
        self.validate().is_ok()
            && position
                .distance_from_origin_m()
                .is_some_and(|distance_m| distance_m <= self.playable_radius_m)
    }

    pub fn accepts_background_position(self, position: StarfieldPositionM) -> bool {
        self.minimum_background_radius_m()
            .ok()
            .zip(position.distance_from_origin_m())
            .is_some_and(|(minimum_radius_m, distance_m)| {
                let tolerance_m = minimum_radius_m * (16.0 * f64::EPSILON);
                distance_m >= minimum_radius_m - tolerance_m
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarfieldFrameError {
    NonFiniteOriginPlacement,
    NonFiniteObserverPosition,
    InvalidSystemOrientation,
}

impl fmt::Display for StarfieldFrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteOriginPlacement => {
                formatter.write_str("starfield origin placement must contain finite meter offsets")
            }
            Self::NonFiniteObserverPosition => {
                formatter.write_str("starfield observer position must contain finite meters")
            }
            Self::InvalidSystemOrientation => formatter
                .write_str("system-to-starfield orientation must be a finite unit quaternion"),
        }
    }
}

impl std::error::Error for StarfieldFrameError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarfieldBoundsError {
    InvalidPlayableRadius,
    InvalidBackgroundGap,
    BackgroundBoundaryOverflow,
}

impl fmt::Display for StarfieldBoundsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlayableRadius => {
                formatter.write_str("starfield playable radius must be finite and positive")
            }
            Self::InvalidBackgroundGap => {
                formatter.write_str("starfield background gap must be finite and positive")
            }
            Self::BackgroundBoundaryOverflow => {
                formatter.write_str("starfield background boundary exceeds representable meters")
            }
        }
    }
}

impl std::error::Error for StarfieldBoundsError {}

#[cfg(test)]
mod tests;
