use std::fmt;

use super::{
    model::{
        BodyId, BodyKind, BodyPath, GeneratedSystem, MinorBodyShapeDescriptor, OrbitElements,
        OrbitalFrameRecord, SpinState,
    },
    orbit::evaluate_system_positions_with_frames,
};

pub const GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION: u32 = 2;

/// A durable, presentation-independent snapshot of one generated system.
///
/// This is a serialization boundary only; file management and full save-game state are separate.
#[derive(Clone, Debug, serde::Deserialize, PartialEq, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedSystemSnapshot {
    pub schema_version: u32,
    pub system: GeneratedSystem,
}

#[derive(Debug)]
pub enum GeneratedSystemSnapshotError {
    Json(serde_json::Error),
    UnsupportedSchemaVersion(u32),
    InvalidSystem(String),
}

impl fmt::Display for GeneratedSystemSnapshotError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => {
                write!(formatter, "invalid generated-system snapshot JSON: {error}")
            }
            Self::UnsupportedSchemaVersion(version) => write!(
                formatter,
                "unsupported generated-system snapshot schema version {version}"
            ),
            Self::InvalidSystem(reason) => {
                write!(formatter, "invalid generated-system snapshot: {reason}")
            }
        }
    }
}

impl std::error::Error for GeneratedSystemSnapshotError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::UnsupportedSchemaVersion(_) | Self::InvalidSystem(_) => None,
        }
    }
}

impl GeneratedSystemSnapshot {
    pub fn from_system(system: GeneratedSystem) -> Result<Self, GeneratedSystemSnapshotError> {
        let snapshot = Self {
            schema_version: GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION,
            system,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub fn to_json(&self) -> Result<String, GeneratedSystemSnapshotError> {
        self.validate()?;
        serde_json::to_string(self).map_err(GeneratedSystemSnapshotError::Json)
    }

    pub fn from_json(json: &str) -> Result<Self, GeneratedSystemSnapshotError> {
        let snapshot: Self =
            serde_json::from_str(json).map_err(GeneratedSystemSnapshotError::Json)?;
        snapshot.validate()?;
        Ok(snapshot)
    }

    fn validate(&self) -> Result<(), GeneratedSystemSnapshotError> {
        if self.schema_version != GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION {
            return Err(GeneratedSystemSnapshotError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.system.generator_version == 0 {
            return Err(GeneratedSystemSnapshotError::InvalidSystem(
                "generator version must be positive".to_owned(),
            ));
        }
        // Settings are provenance here. Restore the recorded system; do not re-resolve them with
        // today's generator rules, which may have changed since this snapshot was written.
        for frame in &self.system.frames {
            if frame.id.system != self.system.id
                || frame
                    .parent_frame
                    .is_some_and(|parent| parent.system != self.system.id)
                || !valid_frame(frame)
            {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(
                    "orbital-frame identifiers or physical records are invalid".to_owned(),
                ));
            }
        }

        for body in &self.system.bodies {
            if body.id.system != self.system.id
                || body
                    .parent
                    .is_some_and(|parent| parent.system != self.system.id)
                || body
                    .parent_frame
                    .is_some_and(|parent| parent.system != self.system.id)
                || !body_kind_matches_path(body.kind, body.id.path)
            {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "body ID {} does not match its system or body kind",
                    body.id
                )));
            }
            if !valid_body(
                body.kind,
                body.minor_body_shape,
                body.minor_moon_properties,
                body.mass_kg,
                body.radius_m,
                body.luminosity_w,
                body.spin,
                body.orbit,
                body.ring_generation.is_some(),
            ) {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "body {} has invalid physical or kind-specific records",
                    body.id
                )));
            }
            let parent_path_is_valid = match body.id.path {
                BodyPath::Moon { planet_index, .. } | BodyPath::MinorMoon { planet_index, .. } => {
                    body.parent == Some(BodyId::planet(self.system.id, planet_index))
                }
                _ => true,
            };
            if !parent_path_is_valid {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "moon {} must orbit its identified host planet",
                    body.id
                )));
            }
        }

        let mut body_positions = Vec::with_capacity(self.system.bodies.len());
        let mut frame_positions = Vec::with_capacity(self.system.frames.len());
        evaluate_system_positions_with_frames(
            &self.system.bodies,
            &self.system.frames,
            0.0,
            &mut body_positions,
            &mut frame_positions,
        )
        .map_err(|error| GeneratedSystemSnapshotError::InvalidSystem(error.to_string()))?;
        Ok(())
    }
}

fn valid_frame(frame: &OrbitalFrameRecord) -> bool {
    frame.mass_kg.is_finite()
        && frame.mass_kg > 0.0
        && frame.relative_orbit.is_none_or(valid_orbit)
        && frame.orbit.is_none_or(valid_orbit)
}

fn valid_body(
    kind: BodyKind,
    shape: Option<MinorBodyShapeDescriptor>,
    minor_moon_properties: Option<super::model::MinorMoonProperties>,
    mass_kg: f64,
    radius_m: f64,
    luminosity_w: Option<f64>,
    spin: SpinState,
    orbit: Option<OrbitElements>,
    has_ring_record: bool,
) -> bool {
    let shape_valid = match (kind, shape) {
        (BodyKind::MinorMoon, Some(descriptor)) => descriptor.is_valid(),
        (BodyKind::MinorMoon, None) | (_, Some(_)) => false,
        (_, None) => true,
    };
    let luminosity_valid = if kind == BodyKind::Star {
        luminosity_w.is_some_and(|value| value.is_finite() && value > 0.0)
    } else {
        luminosity_w.is_none()
    };
    let ring_record_valid = if kind == BodyKind::GasGiant {
        has_ring_record
    } else {
        !has_ring_record
    };
    let minor_moon_properties_valid =
        kind == BodyKind::MinorMoon || minor_moon_properties.is_none();

    mass_kg.is_finite()
        && mass_kg > 0.0
        && radius_m.is_finite()
        && radius_m > 0.0
        && valid_spin(spin)
        && orbit.is_none_or(valid_orbit)
        && shape_valid
        && minor_moon_properties_valid
        && luminosity_valid
        && ring_record_valid
}

fn valid_orbit(orbit: OrbitElements) -> bool {
    orbit.semi_major_axis_m.is_finite()
        && orbit.semi_major_axis_m > 0.0
        && orbit.eccentricity.is_finite()
        && (0.0..1.0).contains(&orbit.eccentricity)
        && orbit.inclination_rad.is_finite()
        && orbit.longitude_ascending_node_rad.is_finite()
        && orbit.argument_of_periapsis_rad.is_finite()
        && orbit.mean_anomaly_at_epoch_rad.is_finite()
        && orbit
            .mean_motion_override_rad_s
            .is_none_or(|rate| rate.is_finite() && rate > 0.0)
}

fn valid_spin(spin: SpinState) -> bool {
    let [x, y, z] = spin.pole_system;
    let pole_length_squared = x * x + y * y + z * z;
    pole_length_squared.is_finite()
        && (pole_length_squared - 1.0).abs() <= 1.0e-9
        && spin.angular_speed_rad_s.is_finite()
        && spin.phase_at_epoch_rad.is_finite()
}

fn body_kind_matches_path(kind: BodyKind, path: BodyPath) -> bool {
    match path {
        BodyPath::Star | BodyPath::StarCompanion { .. } => kind == BodyKind::Star,
        BodyPath::Planet { .. } => matches!(kind, BodyKind::RockyPlanet | BodyKind::GasGiant),
        BodyPath::Moon { .. } => matches!(kind, BodyKind::RockyMoon | BodyKind::IcyMoon),
        BodyPath::MinorMoon { .. } => kind == BodyKind::MinorMoon,
    }
}
