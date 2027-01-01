use std::fmt;

use self::habitability::validate_habitability_screen;
use super::{
    model::{
        BodyId, BodyKind, BodyPath, BodyRecord, GeneratedSystem, OrbitElements, OrbitalFrameRecord,
        SpinState,
    },
    orbit::evaluate_system_positions_with_frames,
};

mod habitability;

pub const GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION: u32 = 9;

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
        // Check the envelope version first. Earlier versions do not contain the current derived
        // habitability sweep state and are rejected rather than being treated as current data.
        let header: SnapshotSchemaHeader =
            serde_json::from_str(json).map_err(GeneratedSystemSnapshotError::Json)?;
        if header.schema_version != GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION {
            return Err(GeneratedSystemSnapshotError::UnsupportedSchemaVersion(
                header.schema_version,
            ));
        }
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
            if !valid_body(body) {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "body {} has invalid physical or kind-specific records",
                    body.id
                )));
            }
            if self.system.generator_version >= 16
                && matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
                && body.major_moon_population.is_none()
            {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "planet {} is missing its major-moon population outcome",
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

        validate_habitability_screen(&self.system)
            .map_err(GeneratedSystemSnapshotError::InvalidSystem)?;

        for host in self
            .system
            .bodies
            .iter()
            .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        {
            let Some(population) = host.major_moon_population else {
                continue;
            };
            let mut generated_count = 0_u8;
            let mut generated_mass_kg = 0.0;
            for moon in self.system.bodies.iter().filter(|body| {
                body.parent == Some(host.id)
                    && matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
            }) {
                generated_count += 1;
                generated_mass_kg += moon.mass_kg;
            }
            let relative_mass_error = (generated_mass_kg - population.generated_mass_kg).abs()
                / population.budget_kg.max(1.0);
            if generated_count != population.generated_count
                || !relative_mass_error.is_finite()
                || relative_mass_error > 1.0e-12
            {
                return Err(GeneratedSystemSnapshotError::InvalidSystem(format!(
                    "major-moon budget outcome for {} does not match its children",
                    host.id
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

#[derive(serde::Deserialize)]
struct SnapshotSchemaHeader {
    schema_version: u32,
}

fn valid_frame(frame: &OrbitalFrameRecord) -> bool {
    frame.mass_kg.is_finite()
        && frame.mass_kg > 0.0
        && frame.relative_orbit.is_none_or(valid_orbit)
        && frame.orbit.is_none_or(valid_orbit)
}

fn valid_body(body: &BodyRecord) -> bool {
    let shape_valid = match (body.kind, body.minor_body_shape) {
        (BodyKind::MinorMoon, Some(descriptor)) => descriptor.is_valid(),
        (BodyKind::MinorMoon, None) | (_, Some(_)) => false,
        (_, None) => true,
    };
    let luminosity_valid = if body.kind.has_intrinsic_luminosity() {
        body.luminosity_w
            .is_some_and(|value| value.is_finite() && value > 0.0)
    } else {
        body.luminosity_w.is_none()
    };
    let accretion_valid = if matches!(body.kind, BodyKind::NeutronStar | BodyKind::BlackHole) {
        body.accretion_disk.is_none_or(|disk| disk.is_valid())
            && (body.kind != BodyKind::BlackHole
                || ((body.radius_m
                    - super::model::black_hole_event_horizon_radius_m(body.mass_kg))
                .abs()
                    <= body.radius_m.abs().max(1.0) * 1.0e-12
                    && body.spin.angular_speed_rad_s == 0.0))
    } else {
        body.accretion_disk.is_none()
    };
    let ring_record_valid = if body.kind == BodyKind::GasGiant {
        body.ring_generation.is_some()
    } else {
        body.ring_generation.is_none()
    };
    let minor_moon_properties_valid =
        body.kind == BodyKind::MinorMoon || body.minor_moon_properties.is_none();
    let major_moon_population_valid = body.major_moon_population.is_none_or(|population| {
        matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant) && population.is_valid()
    });

    body.mass_kg.is_finite()
        && body.mass_kg > 0.0
        && body.radius_m.is_finite()
        && body.radius_m > 0.0
        && valid_spin(body.spin)
        && body.orbit.is_none_or(valid_orbit)
        && shape_valid
        && minor_moon_properties_valid
        && major_moon_population_valid
        && luminosity_valid
        && accretion_valid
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
        BodyPath::Star | BodyPath::StarCompanion { .. } => kind.is_system_center(),
        BodyPath::Planet { .. } => matches!(kind, BodyKind::RockyPlanet | BodyKind::GasGiant),
        BodyPath::Moon { .. } => matches!(kind, BodyKind::RockyMoon | BodyKind::IcyMoon),
        BodyPath::MinorMoon { .. } => kind == BodyKind::MinorMoon,
    }
}
