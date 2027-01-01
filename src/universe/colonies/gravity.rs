use bevy::math::DVec3;

use super::super::model::{BodyId, BodyKind, EARTH_MASS_KG, SOLAR_MASS_KG};
use super::{RocketFlightPhase, RocketRecord};

const MAX_INTEGRATION_STEP_S: f64 = 0.25;
const MAX_INTEGRATION_SUBSTEPS: usize = 120;
const MAX_TRAIL_POINTS: usize = 44;
const MAX_THRUST_ACCEL: f64 = 4.2;
const ARRIVAL_CAPTURE_RADIUS_MULT: f64 = 1.65;
const STAR_GRAVITY_MU_AT_REF: f64 = 28.0;

#[derive(Clone, Copy, Debug)]
pub struct GravityWell {
    pub body_id: BodyId,
    pub kind: BodyKind,
    pub position: DVec3,
    pub mass_kg: f64,
    pub radius: f64,
}

impl GravityWell {
    pub fn effective_mu(&self, reference_star_mass_kg: f64) -> f64 {
        if self.kind.is_system_center() {
            let ratio = (self.mass_kg / reference_star_mass_kg.max(1.0)).clamp(0.15, 25.0);
            STAR_GRAVITY_MU_AT_REF * ratio
        } else {
            let earth_ratio = (self.mass_kg / EARTH_MASS_KG).max(1.0e-4);
            (0.95 * earth_ratio.powf(0.32)).clamp(0.12, 4.5)
        }
    }
}

pub fn reference_star_mass_kg(wells: &[GravityWell]) -> f64 {
    wells
        .iter()
        .filter(|w| w.kind.is_system_center())
        .map(|w| w.mass_kg)
        .fold(0.0_f64, f64::max)
        .max(SOLAR_MASS_KG)
}

/// Evaluates net inverse-square gravitational acceleration from all stars and planets in the system.
pub fn evaluate_gravity(
    position: DVec3,
    wells: &[GravityWell],
    ref_star_mass: f64,
) -> (DVec3, Option<BodyId>) {
    let mut total_accel = DVec3::ZERO;
    let mut dominant_body = None;
    let mut strongest_mag_sq = 0.0;

    for well in wells {
        let delta = well.position - position;
        let dist_sq = delta.length_squared();
        let softening = (well.radius * 1.15).max(0.28);
        let denom = (dist_sq + softening * softening).powf(1.5);
        if denom <= 1.0e-12 || !denom.is_finite() {
            continue;
        }
        let mu = well.effective_mu(ref_star_mass);
        let accel = delta * (mu / denom);
        let mag_sq = accel.length_squared();
        if mag_sq > strongest_mag_sq {
            strongest_mag_sq = mag_sq;
            dominant_body = Some(well.body_id);
        }
        total_accel += accel;
    }

    (total_accel, dominant_body)
}

/// Computes Zero-Effort-Miss (ZEM) guidance thrust so rockets obey gravity while accurately
/// curving into their moving destination planet and performing a retrograde braking capture.
pub fn compute_guidance_thrust(
    position: DVec3,
    velocity: DVec3,
    gravity_accel: DVec3,
    dest_pos: DVec3,
    time_to_go_s: f64,
    progress: f64,
) -> DVec3 {
    let t_go = time_to_go_s.clamp(1.2, 60.0);
    let to_dest = dest_pos - position;

    // Predict ballistic zero-effort position under current velocity + local gravity.
    let zero_effort_pos = position + velocity * t_go + gravity_accel * (0.5 * t_go * t_go);
    let miss = dest_pos - zero_effort_pos;

    // Mid-flight ballistic coast window when already on a good gravity-curved intercept!
    let miss_ratio = miss.length() / to_dest.length().max(1.0);
    if (0.28..0.68).contains(&progress) && miss_ratio < 0.14 {
        return DVec3::ZERO;
    }

    // Proportional-derivative ZEM + terminal velocity damping near capture
    let mut cmd = miss * (2.1 / (t_go * t_go));
    if progress > 0.65 {
        let desired_approach_speed = (to_dest.length() / t_go).min(3.0);
        let desired_vel = to_dest.normalize_or_zero() * desired_approach_speed;
        cmd += (desired_vel - velocity) * 0.55;
    }

    let mag = cmd.length();
    if mag > MAX_THRUST_ACCEL {
        cmd * (MAX_THRUST_ACCEL / mag)
    } else {
        cmd
    }
}

pub fn initialize_rocket_state(
    rocket: &mut RocketRecord,
    wells: &[GravityWell],
    elapsed_seconds: f64,
) -> bool {
    let Some(origin) = wells.iter().find(|w| w.body_id == rocket.origin_body_id) else {
        return false;
    };
    let Some(dest) = wells
        .iter()
        .find(|w| w.body_id == rocket.destination_body_id)
    else {
        return false;
    };

    let chord = dest.position - origin.position;
    let chord_len = chord.length().max(0.5);
    let normal = DVec3::from_array(rocket.arc_normal_system)
        .try_normalize()
        .unwrap_or(DVec3::Z);
    let side = chord.cross(normal).try_normalize().unwrap_or(DVec3::Y);
    let launch_dir =
        (chord.normalize_or_zero() + side * 0.55 + normal * 0.18).normalize_or(DVec3::X);
    let start_pos = origin.position + launch_dir * (origin.radius * 1.25);

    let duration = (rocket.arrival_time_s - rocket.departure_time_s).max(8.0);
    let launch_speed = (chord_len / duration) * 1.28;
    let start_vel = launch_dir * launch_speed;

    rocket.position = start_pos.to_array();
    rocket.velocity = start_vel.to_array();
    rocket.last_sim_time_s = rocket.departure_time_s;
    rocket.initialized = true;
    rocket.trail.clear();
    rocket.trail.push(rocket.position);

    // If staggered at startup (departure_time_s < elapsed_seconds), integrate forward cleanly
    // so starter rockets already sit mid-arc along real gravity curves!
    if elapsed_seconds > rocket.departure_time_s {
        let _ = step_rocket_gravity(rocket, wells, elapsed_seconds);
    } else {
        let ref_mass = reference_star_mass_kg(wells);
        let (grav, dom) = evaluate_gravity(start_pos, wells, ref_mass);
        rocket.gravity_accel = grav.to_array();
        rocket.dominant_gravity_body = dom;
        rocket.thrust_accel = (launch_dir * 2.2).to_array();
    }
    true
}

/// Integrates one rocket forward under real inverse-square gravity + ZEM guidance.
/// Returns `true` if the rocket has arrived at its destination planet.
pub fn step_rocket_gravity(
    rocket: &mut RocketRecord,
    wells: &[GravityWell],
    elapsed_seconds: f64,
) -> bool {
    if !rocket.initialized && !initialize_rocket_state(rocket, wells, elapsed_seconds) {
        return false;
    }
    let Some(dest) = wells
        .iter()
        .find(|w| w.body_id == rocket.destination_body_id)
    else {
        return false;
    };

    let ref_mass = reference_star_mass_kg(wells);
    let dt_total = elapsed_seconds - rocket.last_sim_time_s;
    if dt_total < 0.0 {
        // Clock was rewound via set_simulation_time; re-initialize cleanly.
        rocket.initialized = false;
        return false;
    }
    if dt_total < 1.0e-5 {
        return false;
    }

    let mut pos = DVec3::from_array(rocket.position);
    let mut vel = DVec3::from_array(rocket.velocity);

    // Guard against abrupt scale-mode jumps stranding a rocket far outside the system.
    if let Some(origin) = wells.iter().find(|w| w.body_id == rocket.origin_body_id) {
        let span = (dest.position - origin.position).length().max(2.0);
        if pos.distance(dest.position) > span * 4.5 && pos.distance(origin.position) > span * 4.5 {
            rocket.initialized = false;
            return false;
        }
    }

    let steps =
        ((dt_total / MAX_INTEGRATION_STEP_S).ceil() as usize).clamp(1, MAX_INTEGRATION_SUBSTEPS);
    let dt = (dt_total / steps as f64).min(1.5);
    let mut sim_t = rocket.last_sim_time_s;
    let mut last_grav = DVec3::ZERO;
    let mut last_thrust = DVec3::ZERO;
    let mut last_dom = None;
    let mut arrived = false;

    for _ in 0..steps {
        let progress = rocket.progress(sim_t);
        let t_go = (rocket.arrival_time_s - sim_t).max(1.2);
        let (grav_0, dom_0) = evaluate_gravity(pos, wells, ref_mass);
        let thrust_0 = compute_guidance_thrust(pos, vel, grav_0, dest.position, t_go, progress);
        let accel_0 = grav_0 + thrust_0;

        // Velocity-Verlet position update
        pos += vel * dt + accel_0 * (0.5 * dt * dt);

        // Velocity-Verlet second acceleration evaluation
        let next_t = sim_t + dt;
        let next_progress = rocket.progress(next_t);
        let next_t_go = (rocket.arrival_time_s - next_t).max(1.2);
        let (grav_1, dom_1) = evaluate_gravity(pos, wells, ref_mass);
        let thrust_1 =
            compute_guidance_thrust(pos, vel, grav_1, dest.position, next_t_go, next_progress);
        let accel_1 = grav_1 + thrust_1;

        vel += (accel_0 + accel_1) * (0.5 * dt);
        sim_t = next_t;
        last_grav = grav_1;
        last_thrust = thrust_1;
        last_dom = dom_1.or(dom_0);

        let capture_radius = (dest.radius * ARRIVAL_CAPTURE_RADIUS_MULT).max(0.28);
        if pos.distance(dest.position) <= capture_radius || sim_t >= rocket.arrival_time_s + 6.0 {
            arrived = true;
            break;
        }
    }

    rocket.position = pos.to_array();
    rocket.velocity = vel.to_array();
    rocket.gravity_accel = last_grav.to_array();
    rocket.thrust_accel = last_thrust.to_array();
    rocket.dominant_gravity_body = last_dom;
    rocket.last_sim_time_s = elapsed_seconds;
    rocket.flight_phase = classify_flight_phase(vel, last_thrust, rocket.progress(elapsed_seconds));

    let min_trail_spacing = 0.25;
    let should_push = rocket.trail.last().is_none_or(|&prev| {
        DVec3::from_array(prev).distance_squared(pos) >= min_trail_spacing * min_trail_spacing
    });
    if should_push {
        if rocket.trail.len() >= MAX_TRAIL_POINTS {
            rocket.trail.remove(0);
        }
        rocket.trail.push(rocket.position);
    }

    arrived
}

/// Predicts the future gravity-curved trajectory ahead of the rocket for live trajectory gizmos.
pub fn predict_future_gravity_arc(
    rocket: &RocketRecord,
    wells: &[GravityWell],
    elapsed_seconds: f64,
    samples: usize,
) -> Vec<DVec3> {
    if !rocket.initialized || samples == 0 {
        return Vec::new();
    }
    let Some(dest) = wells
        .iter()
        .find(|w| w.body_id == rocket.destination_body_id)
    else {
        return Vec::new();
    };
    let ref_mass = reference_star_mass_kg(wells);
    let remaining = (rocket.arrival_time_s - elapsed_seconds).clamp(1.0, 60.0);
    let dt = remaining / samples as f64;
    let mut pos = DVec3::from_array(rocket.position);
    let mut vel = DVec3::from_array(rocket.velocity);
    let mut sim_t = elapsed_seconds;
    let mut points = Vec::with_capacity(samples + 1);
    points.push(pos);

    for _ in 0..samples {
        let progress = rocket.progress(sim_t);
        let t_go = (rocket.arrival_time_s - sim_t).max(1.2);
        let (g0, _) = evaluate_gravity(pos, wells, ref_mass);
        let t0 = compute_guidance_thrust(pos, vel, g0, dest.position, t_go, progress);
        let a0 = g0 + t0;
        pos += vel * dt + a0 * (0.5 * dt * dt);
        sim_t += dt;
        let (g1, _) = evaluate_gravity(pos, wells, ref_mass);
        let t1 = compute_guidance_thrust(
            pos,
            vel,
            g1,
            dest.position,
            (rocket.arrival_time_s - sim_t).max(1.2),
            rocket.progress(sim_t),
        );
        vel += (a0 + g1 + t1) * (0.5 * dt);
        points.push(pos);
        if pos.distance(dest.position) <= (dest.radius * ARRIVAL_CAPTURE_RADIUS_MULT).max(0.28) {
            break;
        }
    }

    points
}

fn classify_flight_phase(vel: DVec3, thrust: DVec3, progress: f64) -> RocketFlightPhase {
    if thrust.length_squared() < 1.0e-4 {
        return RocketFlightPhase::BallisticCoast;
    }
    let alignment = vel.normalize_or_zero().dot(thrust.normalize_or_zero());
    if alignment < -0.25 {
        RocketFlightPhase::Decelerating
    } else if alignment > 0.25 {
        RocketFlightPhase::Accelerating
    } else if (0.42..=0.58).contains(&progress) {
        RocketFlightPhase::FlipManeuver
    } else {
        RocketFlightPhase::GravityTurn
    }
}
