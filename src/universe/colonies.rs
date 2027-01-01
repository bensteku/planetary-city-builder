mod gravity;

pub use gravity::{GravityWell, predict_future_gravity_arc};

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

use super::model::{BodyId, BodyKind, BodyRecord, SystemId};

/// Upper bound on active colonies stored in session state.
pub const MAX_COLONIES: usize = 64;
/// Upper bound on active interplanetary rockets simultaneously tracked in flight.
pub const MAX_ACTIVE_ROCKETS: usize = 32;
/// Base interplanetary transfer duration in simulation seconds (calibrated so rockets glide
/// smoothly at default 1x/3x/60x speeds and visibly cross the system!).
const BASE_TRANSIT_DURATION_S: f64 = 42.0;
const POPULATION_PER_ARRIVAL: u64 = 450;

const CARGO_MANIFESTS: [&str; 6] = [
    "Colonists",
    "Habitat Modules",
    "Titanium Alloy",
    "Helium-3 Fuel",
    "Hydroponics",
    "Fusion Cores",
];

const COLONY_NAMES: [&str; 12] = [
    "Vanguard Prime",
    "Ares Landing",
    "Helios Reach",
    "Nova Meridian",
    "Ceres Outpost",
    "Solstice Hub",
    "Hyperion Gate",
    "Eos Station",
    "Vespera Base",
    "Kepler Haven",
    "Aurora Spire",
    "Frontier Nine",
];

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ColonyId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RocketId(pub u64);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RocketFlightPhase {
    Accelerating,
    BallisticCoast,
    GravityTurn,
    FlipManeuver,
    Decelerating,
}

impl RocketFlightPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accelerating => "accelerating",
            Self::BallisticCoast => "ballistic_coast",
            Self::GravityTurn => "gravity_turn",
            Self::FlipManeuver => "flip_maneuver",
            Self::Decelerating => "decelerating",
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ColonyRecord {
    pub id: ColonyId,
    pub system_id: SystemId,
    pub body_id: BodyId,
    pub name: String,
    pub founded_at_s: f64,
    /// Unit surface normal in the host body's local spin frame.
    pub surface_normal_body_local: [f64; 3],
    pub population: u64,
    pub tier: u8,
}

impl ColonyRecord {
    pub fn tier_label(&self) -> &'static str {
        match self.tier {
            1 => "OUTPOST",
            2 => "SETTLEMENT",
            _ => "COLONY HUB",
        }
    }

    pub fn add_population(&mut self, delta: u64) {
        self.population = self.population.saturating_add(delta);
        self.tier = if self.population >= 15_000 {
            3
        } else if self.population >= 4_000 {
            2
        } else {
            1
        };
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct RocketRecord {
    pub id: RocketId,
    pub system_id: SystemId,
    pub origin_body_id: BodyId,
    pub destination_body_id: BodyId,
    pub departure_time_s: f64,
    pub arrival_time_s: f64,
    /// Unit vector defining the orbital loft plane normal in system space.
    pub arc_normal_system: [f64; 3],
    /// Dimensionless lateral/vertical arc loft fraction relative to endpoint separation.
    pub arc_lift_fraction: f64,
    pub cargo_label: String,
    pub auto_loop: bool,
    /// Dynamic gravity-integrated flight state in system display space.
    pub initialized: bool,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    pub gravity_accel: [f64; 3],
    pub thrust_accel: [f64; 3],
    pub dominant_gravity_body: Option<BodyId>,
    pub flight_phase: RocketFlightPhase,
    pub last_sim_time_s: f64,
    pub trail: Vec<[f64; 3]>,
}

impl RocketRecord {
    pub fn progress(&self, elapsed_seconds: f64) -> f64 {
        let duration = (self.arrival_time_s - self.departure_time_s).max(1.0e-3);
        ((elapsed_seconds - self.departure_time_s) / duration).clamp(0.0, 1.0)
    }

    pub fn phase(&self, _elapsed_seconds: f64) -> RocketFlightPhase {
        self.flight_phase
    }
}

/// Authoritative session state for planetary colonies and tracked interplanetary rockets.
#[derive(Resource, Clone, Debug)]
pub struct ColonyNetworkState {
    colonies: Vec<ColonyRecord>,
    rockets: Vec<RocketRecord>,
    next_colony_id: u64,
    next_rocket_id: u64,
    completed_flights: u64,
    seeded_systems: Vec<(SystemId, u64)>,
}

impl Default for ColonyNetworkState {
    fn default() -> Self {
        Self {
            colonies: Vec::new(),
            rockets: Vec::new(),
            next_colony_id: 1,
            next_rocket_id: 1,
            completed_flights: 0,
            seeded_systems: Vec::new(),
        }
    }
}

impl ColonyNetworkState {
    pub fn colonies(&self) -> &[ColonyRecord] {
        &self.colonies
    }

    pub fn rockets(&self) -> &[RocketRecord] {
        &self.rockets
    }

    pub fn completed_flights(&self) -> u64 {
        self.completed_flights
    }

    pub fn colonies_in_system(&self, system_id: SystemId) -> impl Iterator<Item = &ColonyRecord> {
        self.colonies
            .iter()
            .filter(move |colony| colony.system_id == system_id)
    }

    pub fn rockets_in_system(&self, system_id: SystemId) -> impl Iterator<Item = &RocketRecord> {
        self.rockets
            .iter()
            .filter(move |rocket| rocket.system_id == system_id)
    }

    pub fn colony_on_body(&self, body_id: BodyId) -> Option<&ColonyRecord> {
        self.colonies
            .iter()
            .find(|colony| colony.body_id == body_id)
    }

    pub fn establish_colony(
        &mut self,
        body: &BodyRecord,
        elapsed_seconds: f64,
    ) -> Result<&ColonyRecord, String> {
        if body.kind.is_system_center() {
            return Err(
                "cannot establish a planetary colony on a star or compact remnant".to_owned(),
            );
        }
        if self.colony_on_body(body.id).is_some() {
            return Err(format!("body {} already has a colony", body.id));
        }
        if self.colonies.len() >= MAX_COLONIES {
            return Err(format!("maximum colony capacity ({MAX_COLONIES}) reached"));
        }

        let id = ColonyId(self.next_colony_id);
        self.next_colony_id += 1;
        let hash = mix_seed(body.id.system.0 ^ (id.0.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        let lon = ((hash & 0xFFFF) as f64 / 65535.0) * std::f64::consts::TAU;
        let lat = ((((hash >> 16) & 0xFFFF) as f64 / 65535.0) - 0.5) * 0.95;
        let cos_lat = lat.cos();
        let normal = [cos_lat * lon.cos(), cos_lat * lon.sin(), lat.sin()];
        let name = COLONY_NAMES[(id.0 as usize - 1) % COLONY_NAMES.len()].to_owned();
        let initial_pop = match body.kind {
            BodyKind::RockyPlanet => 2_400 + (hash % 3_200),
            BodyKind::RockyMoon | BodyKind::IcyMoon => 1_200 + (hash % 1_600),
            _ => 800 + (hash % 900),
        };
        let mut colony = ColonyRecord {
            id,
            system_id: body.id.system,
            body_id: body.id,
            name,
            founded_at_s: elapsed_seconds,
            surface_normal_body_local: normal,
            population: 0,
            tier: 1,
        };
        colony.add_population(initial_pop);
        self.colonies.push(colony);
        Ok(self.colonies.last().expect("colony was just pushed"))
    }

    pub fn launch_rocket(
        &mut self,
        system_id: SystemId,
        origin_body_id: BodyId,
        destination_body_id: BodyId,
        elapsed_seconds: f64,
        initial_progress_offset: f64,
        auto_loop: bool,
    ) -> Result<&RocketRecord, String> {
        if origin_body_id == destination_body_id {
            return Err("origin and destination bodies must differ".to_owned());
        }
        if self.rockets.len() >= MAX_ACTIVE_ROCKETS {
            return Err(format!(
                "maximum active rocket capacity ({MAX_ACTIVE_ROCKETS}) reached"
            ));
        }
        let id = RocketId(self.next_rocket_id);
        self.next_rocket_id += 1;
        let hash = mix_seed(system_id.0 ^ id.0.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let duration = BASE_TRANSIT_DURATION_S * (0.85 + ((hash & 0xFF) as f64 / 255.0) * 0.55);
        let offset = initial_progress_offset.clamp(0.0, 0.85) * duration;
        let departure_time_s = (elapsed_seconds - offset).max(0.0);
        let arrival_time_s = departure_time_s + duration;
        let tilt = ((((hash >> 8) & 0xFF) as f64 / 255.0) - 0.5) * 0.7;
        let az = (((hash >> 16) & 0xFF) as f64 / 255.0) * std::f64::consts::TAU;
        let nx = tilt.sin() * az.cos();
        let ny = tilt.sin() * az.sin();
        let nz = tilt.cos();
        let lift = 0.24 + (((hash >> 24) & 0xFF) as f64 / 255.0) * 0.16;
        let cargo = CARGO_MANIFESTS[(id.0 as usize) % CARGO_MANIFESTS.len()].to_owned();

        self.rockets.push(RocketRecord {
            id,
            system_id,
            origin_body_id,
            destination_body_id,
            departure_time_s,
            arrival_time_s,
            arc_normal_system: [nx, ny, nz],
            arc_lift_fraction: lift,
            cargo_label: cargo,
            auto_loop,
            initialized: false,
            position: [0.0; 3],
            velocity: [0.0; 3],
            gravity_accel: [0.0; 3],
            thrust_accel: [0.0; 3],
            dominant_gravity_body: None,
            flight_phase: RocketFlightPhase::Accelerating,
            last_sim_time_s: departure_time_s,
            trail: Vec::new(),
        });
        Ok(self.rockets.last().expect("rocket was just pushed"))
    }

    /// Ensures a newly entered or regenerated system starts with starter colonies and live flights.
    pub fn ensure_system_seeded(
        &mut self,
        system_id: SystemId,
        system_seed: u64,
        bodies: &[&BodyRecord],
        elapsed_seconds: f64,
    ) {
        if self
            .seeded_systems
            .iter()
            .any(|&(id, seed)| id == system_id && seed == system_seed)
        {
            return;
        }
        // Clear stale entries if this system_id was regenerated with a new seed.
        self.colonies.retain(|c| c.system_id != system_id);
        self.rockets.retain(|r| r.system_id != system_id);
        self.seeded_systems.retain(|&(id, _)| id != system_id);
        self.seeded_systems.push((system_id, system_seed));

        let mut candidates: Vec<&BodyRecord> = bodies
            .iter()
            .copied()
            .filter(|b| !b.kind.is_system_center() && b.kind != BodyKind::MinorMoon)
            .collect();
        candidates.sort_by_key(|b| match b.kind {
            BodyKind::RockyPlanet => 0,
            BodyKind::RockyMoon | BodyKind::IcyMoon => 1,
            BodyKind::GasGiant => 2,
            _ => 3,
        });

        let mut colonized_ids = Vec::new();
        for body in candidates.into_iter().take(3) {
            if self.establish_colony(body, elapsed_seconds).is_ok() {
                colonized_ids.push(body.id);
            }
        }

        if colonized_ids.len() >= 2 {
            for idx in 0..colonized_ids.len() {
                let origin = colonized_ids[idx];
                let dest = colonized_ids[(idx + 1) % colonized_ids.len()];
                let staggered = (idx as f64) * 0.28 + 0.12;
                let _ =
                    self.launch_rocket(system_id, origin, dest, elapsed_seconds, staggered, true);
            }
        }
    }

    /// Integrates active rockets under system gravity, processes arrivals, and loops shuttles.
    pub fn advance_with_gravity(
        &mut self,
        active_system_id: SystemId,
        elapsed_seconds: f64,
        wells: &[GravityWell],
    ) {
        let mut arrived: Vec<RocketRecord> = Vec::new();
        let mut remaining = Vec::with_capacity(self.rockets.len());
        for mut rocket in self.rockets.drain(..) {
            if rocket.system_id == active_system_id {
                let done = gravity::step_rocket_gravity(&mut rocket, wells, elapsed_seconds);
                if done {
                    arrived.push(rocket);
                    continue;
                }
            }
            remaining.push(rocket);
        }
        self.rockets = remaining;

        for rocket in arrived {
            self.completed_flights += 1;
            if let Some(colony) = self
                .colonies
                .iter_mut()
                .find(|c| c.body_id == rocket.destination_body_id)
            {
                colony.add_population(POPULATION_PER_ARRIVAL);
            }
            if rocket.auto_loop {
                let next_dest = self
                    .next_colony_target(
                        active_system_id,
                        rocket.destination_body_id,
                        rocket.origin_body_id,
                    )
                    .unwrap_or(rocket.origin_body_id);
                let _ = self.launch_rocket(
                    active_system_id,
                    rocket.destination_body_id,
                    next_dest,
                    elapsed_seconds,
                    0.0,
                    true,
                );
            }
        }
    }

    pub fn next_colony_target(
        &self,
        system_id: SystemId,
        origin_body_id: BodyId,
        fallback_body_id: BodyId,
    ) -> Option<BodyId> {
        let system_colonies: Vec<BodyId> = self
            .colonies_in_system(system_id)
            .map(|c| c.body_id)
            .collect();
        if system_colonies.len() < 2 {
            return None;
        }
        if let Some(pos) = system_colonies.iter().position(|&id| id == origin_body_id) {
            let candidate = system_colonies[(pos + 1) % system_colonies.len()];
            if candidate != origin_body_id {
                return Some(candidate);
            }
        }
        system_colonies
            .into_iter()
            .find(|&id| id != origin_body_id)
            .or((fallback_body_id != origin_body_id).then_some(fallback_body_id))
    }
}

fn mix_seed(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}
