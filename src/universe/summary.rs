use std::collections::HashMap;

use super::model::{
    ASTRONOMICAL_UNIT_M, BodyId, BodyKind, BodyRecord, EARTH_MASS_KG, EARTH_RADIUS_M,
    GeneratedSystem, OrbitalFrameId, OrbitalFrameRecord, SOLAR_LUMINOSITY_W, SOLAR_MASS_KG,
    SOLAR_RADIUS_M,
};

const SECONDS_PER_DAY: f64 = 86_400.0;
const DAYS_PER_YEAR: f64 = 365.25;

/// Format a stable, human-readable overview of a generated system and its provenance.
pub fn format_system_summary(system: &GeneratedSystem) -> String {
    let bodies_by_id: HashMap<BodyId, &BodyRecord> =
        system.bodies.iter().map(|body| (body.id, body)).collect();
    let frames_by_id: HashMap<OrbitalFrameId, &OrbitalFrameRecord> = system
        .frames
        .iter()
        .map(|frame| (frame.id, frame))
        .collect();
    let central_objects = system
        .bodies
        .iter()
        .filter(|body| body.kind.is_system_center())
        .count();
    let planets = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
        .count();
    let major_moons = system
        .bodies
        .iter()
        .filter(|body| matches!(body.kind, BodyKind::RockyMoon | BodyKind::IcyMoon))
        .count();
    let minor_moons = system
        .bodies
        .iter()
        .filter(|body| body.kind == BodyKind::MinorMoon)
        .count();

    let mut output = format!(
        "System {} | seed {} | generator v{}\nBodies: {} ({} central objects, {} planets, {} major moons, {} minor moons) | orbital frames: {}\n",
        system.id.0,
        system.seed,
        system.generator_version,
        system.bodies.len(),
        central_objects,
        planets,
        major_moons,
        minor_moons,
        system.frames.len()
    );

    for frame in &system.frames {
        let parent = frame
            .parent_frame
            .map_or_else(|| "system origin".to_owned(), |id| id.to_string());
        let mut line = format!(
            "{}  mass={:.4} M_sun  parent={}  mass_source=derived",
            frame.id,
            frame.mass_kg / SOLAR_MASS_KG,
            parent
        );
        if let Some(orbit) = frame.orbit {
            let period = frame
                .parent_frame
                .and_then(|id| frames_by_id.get(&id).copied())
                .map(|parent| orbit.period_with_total_mass_s(parent.mass_kg));
            line.push_str(&format_orbit(orbit, period, true));
            line.push_str(if frame.orbit_is_override {
                "  orbit_source=authored"
            } else {
                "  orbit_source=generated"
            });
        }
        if let Some(orbit) = frame.relative_orbit {
            let period = orbit.period_with_total_mass_s(frame.mass_kg);
            line.push_str("  pair_relative");
            line.push_str(&format_orbit(orbit, Some(period), true));
            line.push_str(if frame.relative_orbit_is_override {
                "  relative_orbit_source=authored"
            } else {
                "  relative_orbit_source=generated"
            });
        }
        line.push('\n');
        output.push_str(&line);
    }

    for body in &system.bodies {
        let line = match body.kind {
            BodyKind::Star
            | BodyKind::BrownDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::BlackHole => format_central_object(body, &frames_by_id),
            BodyKind::RockyPlanet | BodyKind::GasGiant => {
                format_orbiting_body(body, &bodies_by_id, &frames_by_id, true)
            }
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {
                format_orbiting_body(body, &bodies_by_id, &frames_by_id, false)
            }
        };
        output.push_str(&line);
    }
    output
}

fn format_central_object(
    body: &BodyRecord,
    frames_by_id: &HashMap<OrbitalFrameId, &OrbitalFrameRecord>,
) -> String {
    let luminosity = body.emitted_luminosity_w().unwrap_or(0.0) / SOLAR_LUMINOSITY_W;
    let luminosity_kind = match (body.kind, body.accretion_disk.is_some()) {
        (BodyKind::BlackHole, true) => "accretion_disk",
        (BodyKind::BlackHole, false) => "none",
        (BodyKind::NeutronStar, true) => "intrinsic+accretion_disk",
        _ => "intrinsic",
    };
    let mut line = format!(
        "{}  {}  mass={:.4} M_sun  radius={:.4} R_sun  emitted_luminosity={:.4} L_sun  luminosity_kind={}  mass_source={}  radius_source={}  luminosity_source={}",
        body.id,
        body.kind.as_str(),
        body.mass_kg / SOLAR_MASS_KG,
        body.radius_m / SOLAR_RADIUS_M,
        luminosity,
        luminosity_kind,
        source_name(body.mass_is_override),
        source_name(body.radius_is_override),
        source_name(body.luminosity_is_override),
    );
    if let Some(disk) = body.accretion_disk {
        line.push_str(&format!(
            "  disk_source={}  disk_inner_radius={:.3e} m  disk_outer_radius={:.3e} m  disk_luminosity={:.4} L_sun",
            match disk.source {
                super::model::AccretionDiskSource::FallbackDebris => "fallback_debris",
                super::model::AccretionDiskSource::AmbientCapture => "ambient_capture",
            },
            disk.inner_radius_m,
            disk.outer_radius_m,
            disk.bolometric_luminosity_w / SOLAR_LUMINOSITY_W,
        ));
    }
    if let Some(orbit) = body.orbit {
        let period_s = body
            .parent_frame
            .and_then(|id| frames_by_id.get(&id).copied())
            .map(|frame| orbit.period_with_total_mass_s(frame.mass_kg));
        line.push_str(&format_orbit(orbit, period_s, true));
        line.push_str(if body.orbit_is_override {
            "  orbit_source=authored"
        } else {
            "  orbit_source=generated"
        });
    }
    line.push_str(&format_spin(body));
    line.push('\n');
    line
}

fn format_orbiting_body(
    body: &BodyRecord,
    bodies_by_id: &HashMap<BodyId, &BodyRecord>,
    frames_by_id: &HashMap<OrbitalFrameId, &OrbitalFrameRecord>,
    is_planet: bool,
) -> String {
    let parent = body
        .parent
        .map(|id| id.to_string())
        .or_else(|| body.parent_frame.map(|id| id.to_string()))
        .unwrap_or_else(|| "unknown".to_owned());
    let mut line = format!(
        "{}  {}  parent={}  mass={:.4} M_earth  radius={:.4} R_earth",
        body.id,
        body.kind.as_str(),
        parent,
        body.mass_kg / EARTH_MASS_KG,
        body.radius_m / EARTH_RADIUS_M
    );
    if body.mass_is_override {
        line.push_str("  mass_source=authored");
    }
    if body.radius_is_override {
        line.push_str("  radius_source=authored");
    }
    if let Some(properties) = body.minor_moon_properties {
        let density_kg_m3 =
            body.mass_kg / ((4.0 / 3.0) * std::f64::consts::PI * body.radius_m.powi(3));
        line.push_str(&format!(
            "  material={}  bulk_density={:.0} kg/m^3  orbit_class={}  spin_state={}",
            properties.material.as_str(),
            density_kg_m3,
            properties.orbit_class.as_str(),
            if properties.is_synchronous {
                "synchronous"
            } else {
                "free"
            },
        ));
    }

    if let Some(orbit) = body.orbit {
        let period_s = body
            .parent
            .and_then(|id| bodies_by_id.get(&id).copied())
            .map(|parent| orbit.period_s(parent.mass_kg, body.mass_kg))
            .or_else(|| {
                body.parent_frame
                    .and_then(|id| frames_by_id.get(&id).copied())
                    .map(|parent| {
                        orbit.period_with_total_mass_s(
                            parent.mass_kg
                                + if body.kind.is_system_center() {
                                    0.0
                                } else {
                                    body.mass_kg
                                },
                        )
                    })
            });
        line.push_str(&format_orbit(orbit, period_s, is_planet));
        line.push_str(if body.orbit_is_override {
            "  orbit_source=authored"
        } else {
            "  orbit_source=generated"
        });
    }

    line.push_str(&format_spin(body));
    line.push('\n');
    line
}

fn format_spin(body: &BodyRecord) -> String {
    let period_s = if body.spin.angular_speed_rad_s == 0.0 {
        f64::INFINITY
    } else {
        std::f64::consts::TAU / body.spin.angular_speed_rad_s.abs()
    };
    format!(
        "  spin_period={period_s:.4} s  spin_rate={:.8} rad/s  spin_phase={:.4} rad  spin_pole=[{:.4},{:.4},{:.4}]  spin_source={}",
        body.spin.angular_speed_rad_s,
        body.spin.phase_at_epoch_rad,
        body.spin.pole_system[0],
        body.spin.pole_system[1],
        body.spin.pole_system[2],
        source_name(body.spin_is_override),
    )
}

fn source_name(is_override: bool) -> &'static str {
    if is_override { "authored" } else { "generated" }
}

fn format_orbit(
    orbit: super::model::OrbitElements,
    period_s: Option<f64>,
    is_planet_scale: bool,
) -> String {
    let distance = if is_planet_scale {
        orbit.semi_major_axis_m / ASTRONOMICAL_UNIT_M
    } else {
        orbit.semi_major_axis_m / 1_000.0
    };
    let period = period_s.map_or_else(
        || "unknown".to_owned(),
        |period| {
            if is_planet_scale {
                format!("{:.4} yr", period / (SECONDS_PER_DAY * DAYS_PER_YEAR))
            } else {
                format!("{:.4} d", period / SECONDS_PER_DAY)
            }
        },
    );
    let unit = if is_planet_scale { "AU" } else { "km" };
    format!(
        "  orbit={distance:.4} {unit}  e={:.3}  i={:.2} deg  node={:.2} deg  periapsis={:.2} deg  mean_anomaly={:.2} deg  period={period}",
        orbit.eccentricity,
        orbit.inclination_rad.to_degrees(),
        orbit.longitude_ascending_node_rad.to_degrees(),
        orbit.argument_of_periapsis_rad.to_degrees(),
        orbit.mean_anomaly_at_epoch_rad.to_degrees(),
    )
}
