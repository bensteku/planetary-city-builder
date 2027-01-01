use super::constants::*;
use super::identity::{BodyId, OrbitalFrameId};
use super::major_moon::MajorMoonPopulationOutcome;
use super::minor_moon::MinorMoonProperties;
use super::rings::RingGenerationOutcome;
use bevy::prelude::Component;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BodyKind {
    Star,
    BrownDwarf,
    WhiteDwarf,
    NeutronStar,
    BlackHole,
    RockyPlanet,
    GasGiant,
    RockyMoon,
    IcyMoon,
    MinorMoon,
}

impl BodyKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Star => "star",
            Self::BrownDwarf => "brown-dwarf",
            Self::WhiteDwarf => "white-dwarf",
            Self::NeutronStar => "neutron-star",
            Self::BlackHole => "black-hole",
            Self::RockyPlanet => "rocky-planet",
            Self::GasGiant => "gas-giant",
            Self::RockyMoon => "rocky-moon",
            Self::IcyMoon => "icy-moon",
            Self::MinorMoon => "minor-moon",
        }
    }

    pub const fn is_system_center(self) -> bool {
        matches!(
            self,
            Self::Star | Self::BrownDwarf | Self::WhiteDwarf | Self::NeutronStar | Self::BlackHole
        )
    }

    pub const fn has_intrinsic_luminosity(self) -> bool {
        matches!(
            self,
            Self::Star | Self::BrownDwarf | Self::WhiteDwarf | Self::NeutronStar
        )
    }
}

/// Explicit emitted power from accreting material around a compact object.
/// The disk's shape and color remain presentation inputs derived separately.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AccretionDiskState {
    pub source: AccretionDiskSource,
    /// Generated disk angular-momentum axis in the system reference frame.
    /// Older snapshots without this field use the system reference-plane normal.
    #[serde(default = "default_accretion_disk_pole_system")]
    pub pole_system: [f64; 3],
    /// Physical inner edge in meters. This is separate from the rendered disk envelope.
    pub inner_radius_m: f64,
    /// Physical outer edge in meters. This defines the disk's planetary interaction zone.
    pub outer_radius_m: f64,
    pub bolometric_luminosity_w: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccretionDiskSource {
    FallbackDebris,
    AmbientCapture,
}

impl AccretionDiskState {
    pub fn is_valid(self) -> bool {
        let pole = bevy::math::DVec3::from_array(self.pole_system);
        pole.is_finite()
            && (pole.length_squared() - 1.0).abs() <= 1.0e-10
            && self.inner_radius_m.is_finite()
            && self.inner_radius_m > 0.0
            && self.outer_radius_m.is_finite()
            && self.outer_radius_m > self.inner_radius_m
            && self.bolometric_luminosity_w.is_finite()
            && self.bolometric_luminosity_w > 0.0
    }
}

fn default_accretion_disk_pole_system() -> [f64; 3] {
    [0.0, 0.0, 1.0]
}

/// Durable input to deterministic minor-body mesh and surface-appearance generation.
/// Generated meshes and surface caches are presentation products, not authoritative data.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MinorBodyShapeDescriptor {
    pub generator_version: u32,
    pub seed: u64,
}

impl MinorBodyShapeDescriptor {
    pub const fn is_valid(self) -> bool {
        self.generator_version == MINOR_BODY_SHAPE_GENERATOR_VERSION
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct OrbitElements {
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    /// Inclination from the shared system reference plane (XY), in radians.
    pub inclination_rad: f64,
    /// Ascending-node longitude measured in the shared system reference plane, in radians.
    pub longitude_ascending_node_rad: f64,
    pub argument_of_periapsis_rad: f64,
    pub mean_anomaly_at_epoch_rad: f64,
    /// Optional explicit override. `None` derives the rate from Kepler's third law.
    #[serde(default)]
    pub mean_motion_override_rad_s: Option<f64>,
}

impl OrbitElements {
    pub fn is_valid(self) -> bool {
        self.semi_major_axis_m.is_finite()
            && self.semi_major_axis_m >= MIN_ORBIT_SEMI_MAJOR_AXIS_M
            && self.semi_major_axis_m <= MAX_ORBIT_SEMI_MAJOR_AXIS_M
            && self.eccentricity.is_finite()
            && (0.0..1.0).contains(&self.eccentricity)
            && self.inclination_rad.is_finite()
            && self.longitude_ascending_node_rad.is_finite()
            && self.argument_of_periapsis_rad.is_finite()
            && self.mean_anomaly_at_epoch_rad.is_finite()
            && self.mean_motion_override_rad_s.is_none_or(|rate| {
                rate.is_finite()
                    && (MIN_AUTHORED_ORBITAL_RATE_RAD_S..=MAX_AUTHORED_ORBITAL_RATE_RAD_S)
                        .contains(&rate)
            })
    }

    pub fn mean_motion_rad_s(self, parent_mass_kg: f64, orbiting_mass_kg: f64) -> f64 {
        self.mean_motion_for_total_mass(parent_mass_kg + orbiting_mass_kg)
    }

    pub fn mean_motion_for_total_mass(self, total_mass_kg: f64) -> f64 {
        self.mean_motion_override_rad_s.unwrap_or_else(|| {
            (GRAVITATIONAL_CONSTANT * total_mass_kg / self.semi_major_axis_m.powi(3)).sqrt()
        })
    }

    pub fn period_s(self, parent_mass_kg: f64, orbiting_mass_kg: f64) -> f64 {
        self.period_with_total_mass_s(parent_mass_kg + orbiting_mass_kg)
    }

    pub fn period_with_total_mass_s(self, total_mass_kg: f64) -> f64 {
        std::f64::consts::TAU / self.mean_motion_for_total_mass(total_mass_kg)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SpinState {
    /// Unit spin-pole vector in the system reference frame.
    pub pole_system: [f64; 3],
    /// Signed spin rate around the body's local +Z axis.
    pub angular_speed_rad_s: f64,
    /// Prime-meridian phase at simulation time zero, in radians.
    pub phase_at_epoch_rad: f64,
}

impl Default for SpinState {
    fn default() -> Self {
        Self {
            pole_system: [0.0, 0.0, 1.0],
            angular_speed_rad_s: 0.0,
            phase_at_epoch_rad: 0.0,
        }
    }
}

impl SpinState {
    pub fn is_valid(self) -> bool {
        let [x, y, z] = self.pole_system;
        let pole_length_squared = x * x + y * y + z * z;
        pole_length_squared.is_finite()
            && (pole_length_squared - 1.0).abs() <= 1.0e-9
            && self.angular_speed_rad_s.is_finite()
            && self.angular_speed_rad_s.abs() <= MAX_SPIN_RATE_RAD_S
            && self.phase_at_epoch_rad.is_finite()
    }

    pub fn orientation_at_seconds(self, time_s: f64) -> Option<bevy::math::DQuat> {
        if !self.is_valid() || !time_s.is_finite() {
            return None;
        }
        let [x, y, z] = self.pole_system;
        let pole = bevy::math::DVec3::new(x, y, z);
        let alignment = bevy::math::DQuat::from_rotation_arc(bevy::math::DVec3::Z, pole);
        let phase_delta = if self.angular_speed_rad_s == 0.0 {
            0.0
        } else {
            let cycle_seconds = std::f64::consts::TAU / self.angular_speed_rad_s.abs();
            (time_s.rem_euclid(cycle_seconds) * self.angular_speed_rad_s)
                .rem_euclid(std::f64::consts::TAU)
        };
        let phase = (self.phase_at_epoch_rad + phase_delta).rem_euclid(std::f64::consts::TAU);
        Some(alignment * bevy::math::DQuat::from_rotation_z(phase))
    }
}

#[derive(Component, Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitalFrameRecord {
    pub id: OrbitalFrameId,
    pub parent_frame: Option<OrbitalFrameId>,
    pub mass_kg: f64,
    /// Relative Keplerian orbit of this frame's two barycentric children, if paired.
    pub relative_orbit: Option<OrbitElements>,
    pub relative_orbit_is_override: bool,
    /// Orbit of this frame's barycenter around its parent frame.
    pub orbit: Option<OrbitElements>,
    pub orbit_is_override: bool,
}

#[derive(Component, Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRecord {
    pub id: BodyId,
    /// Stored display name; the generation pipeline currently initializes it from `id`.
    pub name: String,
    pub parent: Option<BodyId>,
    /// Structural barycenter parent; mutually exclusive with `parent`.
    pub parent_frame: Option<OrbitalFrameId>,
    pub kind: BodyKind,
    pub mass_kg: f64,
    pub radius_m: f64,
    /// Intrinsic bolometric luminosity for ordinary stars and luminous remnants.
    pub luminosity_w: Option<f64>,
    pub luminosity_is_override: bool,
    pub radius_is_override: bool,
    pub mass_is_override: bool,
    pub spin: SpinState,
    pub spin_is_override: bool,
    /// Present only when a neutron star or black hole has explicitly represented accreting material.
    #[serde(default)]
    #[serde(alias = "black_hole_accretion_disk")]
    pub accretion_disk: Option<AccretionDiskState>,
    pub orbit: Option<OrbitElements>,
    pub orbit_is_override: bool,
    /// Present only for minor moons; the generated mesh is rebuilt from this descriptor.
    #[serde(default)]
    pub minor_body_shape: Option<MinorBodyShapeDescriptor>,
    /// Generated physical composition and dynamical class for minor moons.
    #[serde(default)]
    pub minor_moon_properties: Option<MinorMoonProperties>,
    /// Generation result for gas giants; absent for stars, rocky planets and moons.
    pub ring_generation: Option<RingGenerationOutcome>,
    /// Generated major-moon budget and population result; present only for planets.
    #[serde(default)]
    pub major_moon_population: Option<MajorMoonPopulationOutcome>,
}

impl BodyRecord {
    pub fn emitted_luminosity_w(&self) -> Option<f64> {
        if self.kind == BodyKind::BlackHole {
            return self.accretion_disk.map(|disk| disk.bolometric_luminosity_w);
        }
        if self.kind.has_intrinsic_luminosity() {
            let intrinsic = self.luminosity_w?;
            let accretion = if self.kind == BodyKind::NeutronStar {
                self.accretion_disk
                    .map_or(0.0, |disk| disk.bolometric_luminosity_w)
            } else {
                0.0
            };
            Some(intrinsic + accretion)
        } else {
            None
        }
    }

    pub fn surface_gravity_m_s2(&self) -> f64 {
        GRAVITATIONAL_CONSTANT * self.mass_kg / self.radius_m.powi(2)
    }
}
