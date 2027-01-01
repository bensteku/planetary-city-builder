use bevy::prelude::World;
use serde_json::{Value, json};

use crate::universe::{ColonyNetworkState, GeneratedSystemMetadata, SandboxClock};

pub(super) fn colony_network_json(world: &World) -> Value {
    let Some(network) = world.get_resource::<ColonyNetworkState>() else {
        return json!({ "colonies": [], "rockets": [], "completed_flights": 0 });
    };
    let system_id = world.resource::<GeneratedSystemMetadata>().id;
    let elapsed = world.resource::<SandboxClock>().elapsed_seconds();

    let colonies: Vec<Value> = network
        .colonies_in_system(system_id)
        .map(|colony| {
            json!({
                "id": colony.id.0,
                "body_id": colony.body_id,
                "name": colony.name,
                "population": colony.population,
                "tier": colony.tier,
                "founded_at_s": colony.founded_at_s,
                "surface_normal_body_local": colony.surface_normal_body_local,
            })
        })
        .collect();

    let rockets: Vec<Value> = network
        .rockets_in_system(system_id)
        .map(|rocket| {
            let grav_mag = (rocket.gravity_accel[0].powi(2)
                + rocket.gravity_accel[1].powi(2)
                + rocket.gravity_accel[2].powi(2))
            .sqrt();
            let thrust_mag = (rocket.thrust_accel[0].powi(2)
                + rocket.thrust_accel[1].powi(2)
                + rocket.thrust_accel[2].powi(2))
            .sqrt();
            json!({
                "id": rocket.id.0,
                "origin_body_id": rocket.origin_body_id,
                "destination_body_id": rocket.destination_body_id,
                "departure_time_s": rocket.departure_time_s,
                "arrival_time_s": rocket.arrival_time_s,
                "progress": rocket.progress(elapsed),
                "phase": rocket.phase(elapsed).as_str(),
                "cargo": rocket.cargo_label,
                "auto_loop": rocket.auto_loop,
                "gravity_accel_du_s2": grav_mag,
                "thrust_accel_du_s2": thrust_mag,
                "dominant_gravity_body": rocket.dominant_gravity_body,
            })
        })
        .collect();

    json!({
        "colonies": colonies,
        "rockets": rockets,
        "completed_flights": network.completed_flights(),
    })
}
