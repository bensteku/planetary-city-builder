use std::collections::HashMap;

use super::model::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyRecord, EARTH_MASS_KG, EARTH_RADIUS_M,
    GeneratedSystem, SOLAR_MASS_KG, SOLAR_RADIUS_M,
};

const SECONDS_PER_DAY: f64 = 86_400.0;
const DAYS_PER_YEAR: f64 = 365.25;

/// Format a stable, human-readable overview of a generated system.
pub fn format_system_summary(system: &GeneratedSystem) -> String {
    let bodies_by_id: HashMap<BodyId, &BodyRecord> =
        system.bodies.iter().map(|body| (body.id, body)).collect();
    let stars = system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::Star)
        .count();
    let planets = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .count();
    let moons = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .count();

    let mut output = format!(
        "System {} | seed {} | generator v{}\nBodies: {} ({} star, {} planets, {} moons)\n",
        system.id.0,
        system.seed,
        system.generator_version,
        system.bodies.len(),
        stars,
        planets,
        moons
    );

    for body in &system.bodies {
        let line = match body.kind {
            BodyKind::Star => format!(
                "{}  {}  mass={:.4} M☉  radius={:.4} R☉\n",
                body.id,
                body.kind.as_str(),
                body.mass_kg / SOLAR_MASS_KG,
                body.radius_m / SOLAR_RADIUS_M
            ),
            BodyKind::RockyPlanet | BodyKind::GasGiant => {
                format_orbiting_body(body, &bodies_by_id, true)
            }
            BodyKind::RockyMoon | BodyKind::IcyMoon => {
                format_orbiting_body(body, &bodies_by_id, false)
            }
        };
        output.push_str(&line);
    }
    output
}

fn format_orbiting_body(
    body: &BodyRecord,
    bodies_by_id: &HashMap<BodyId, &BodyRecord>,
    is_planet: bool,
) -> String {
    let parent = body
        .parent
        .map_or_else(|| "unknown".to_owned(), |id| id.to_string());
    let mut line = format!(
        "{}  {}  parent={}  mass={:.4} M⊕  radius={:.4} R⊕",
        body.id,
        body.kind.as_str(),
        parent,
        body.mass_kg / EARTH_MASS_KG,
        body.radius_m / EARTH_RADIUS_M
    );

    if let (Some(orbit), Some(parent_body)) = (
        body.orbit,
        body.parent.and_then(|id| bodies_by_id.get(&id).copied()),
    ) {
        let period_s = orbit.period_s(parent_body.mass_kg, body.mass_kg);
        if is_planet {
            line.push_str(&format!(
                "  orbit={:.4} AU  e={:.3}  i={:.2} deg  period={:.4} yr",
                orbit.semi_major_axis_m / ASTRONOMICAL_UNIT_M,
                orbit.eccentricity,
                orbit.inclination_rad.to_degrees(),
                period_s / (SECONDS_PER_DAY * DAYS_PER_YEAR)
            ));
        } else {
            line.push_str(&format!(
                "  orbit={:.0} km  e={:.3}  i={:.2} deg  period={:.4} d",
                orbit.semi_major_axis_m / 1_000.0,
                orbit.eccentricity,
                orbit.inclination_rad.to_degrees(),
                period_s / SECONDS_PER_DAY
            ));
        }
    }
    line.push('\n');
    line
}
