use crate::presentation::actions::GameAction;
use crate::universe::{
    BodyKind, BodyRecord, GeneratedSystemMetadata, HabitabilityScreenRuntime, OrbitalFrameRecord,
};

pub(in crate::presentation::scene) fn schedule_body_edit_rebuild(
    action: GameAction,
    edited_body_kind: BodyKind,
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    metadata: &GeneratedSystemMetadata,
    runtime: &mut HabitabilityScreenRuntime,
) {
    let full_rebuild = edited_body_kind.is_system_center()
        && matches!(
            action,
            GameAction::SetBodyMass { .. }
                | GameAction::SetBodyRadius { .. }
                | GameAction::SetStarLuminosity { .. }
                | GameAction::SetBodyOrbit { .. }
        );
    let planet_orbit_edit = matches!(action, GameAction::SetBodyOrbit { .. })
        && matches!(edited_body_kind, BodyKind::RockyPlanet | BodyKind::GasGiant);
    if !full_rebuild && !planet_orbit_edit {
        return;
    }

    let (stars, planets) = screen_body_records(bodies);
    let settings = metadata.resolved_config.clone();
    if full_rebuild {
        runtime.request_full_rebuild(stars, planets, frames.to_vec(), settings);
    } else {
        runtime.request_planet_assessment_refresh(stars, planets, frames.to_vec(), settings);
    }
}

pub(in crate::presentation::scene) fn schedule_frame_edit_rebuild(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    metadata: &GeneratedSystemMetadata,
    runtime: &mut HabitabilityScreenRuntime,
) {
    let (stars, planets) = screen_body_records(bodies);
    runtime.request_full_rebuild(
        stars,
        planets,
        frames.to_vec(),
        metadata.resolved_config.clone(),
    );
}

fn screen_body_records(bodies: &[BodyRecord]) -> (Vec<BodyRecord>, Vec<BodyRecord>) {
    let mut stars = Vec::new();
    let mut planets = Vec::new();
    for body in bodies {
        match body.kind {
            BodyKind::Star
            | BodyKind::BrownDwarf
            | BodyKind::WhiteDwarf
            | BodyKind::NeutronStar
            | BodyKind::BlackHole => stars.push(body.clone()),
            BodyKind::RockyPlanet | BodyKind::GasGiant => planets.push(body.clone()),
            BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {}
        }
    }
    (stars, planets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{
        CountRange, GeneratedSystemMetadata, GenerationConfig, GenerationOverrides,
        HabitabilityScreenFreshness, HabitabilityScreenRuntime, HabitabilityScreenSettings,
        SystemId, generate_system,
    };
    use std::{thread, time::Duration};

    #[test]
    fn star_edit_rebuilds_grid_and_planet_orbit_edit_refreshes_assessment_only() {
        let config = GenerationConfig {
            overrides: GenerationOverrides {
                star_count: Some(CountRange::new(1, 1)),
                planet_count: Some(CountRange::new(1, 1)),
                ..GenerationOverrides::default()
            },
            habitability_screen: HabitabilityScreenSettings {
                cells_per_side: 8,
                stellar_phase_samples: 4,
                ..HabitabilityScreenSettings::default()
            },
            ..GenerationConfig::default()
        };
        let system = generate_system(SystemId(74), 42, &config).expect("test system");
        let metadata = GeneratedSystemMetadata {
            id: system.id,
            name: system.name.clone(),
            seed: system.seed,
            generator_version: system.generator_version,
            config: system.config,
            resolved_config: system.resolved_config.clone(),
            frame_ids: system.frames.iter().map(|frame| frame.id).collect(),
        };
        let mut bodies = system.bodies.clone();
        let mut runtime = HabitabilityScreenRuntime::new(system.habitability_screen.clone());

        let star_index = bodies
            .iter()
            .position(|body| body.kind.is_system_center())
            .expect("generated star");
        let star_id = bodies[star_index].id;
        let luminosity_w = bodies[star_index].luminosity_w.unwrap() * 2.0;
        bodies[star_index].luminosity_w = Some(luminosity_w);
        schedule_body_edit_rebuild(
            GameAction::SetStarLuminosity {
                body_id: star_id,
                luminosity_w,
            },
            BodyKind::Star,
            &bodies,
            &system.frames,
            &metadata,
            &mut runtime,
        );
        wait_until_current(&mut runtime);
        assert_ne!(
            runtime.screen().families,
            system.habitability_screen.families
        );

        let old_families = runtime.screen().families.clone();
        let planet_index = bodies
            .iter()
            .position(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
            .expect("generated planet");
        let mut orbit = bodies[planet_index].orbit.unwrap();
        orbit.semi_major_axis_m = 1.0e14;
        bodies[planet_index].orbit = Some(orbit);
        schedule_body_edit_rebuild(
            GameAction::SetBodyOrbit {
                body_id: bodies[planet_index].id,
                orbit,
            },
            bodies[planet_index].kind,
            &bodies,
            &system.frames,
            &metadata,
            &mut runtime,
        );
        wait_until_current(&mut runtime);

        assert_eq!(runtime.screen().families, old_families);
        assert!(!runtime.screen().planet_assessments[0].stable_family_orbit);
        assert_eq!(runtime.freshness(), HabitabilityScreenFreshness::Current);
    }

    fn wait_until_current(runtime: &mut HabitabilityScreenRuntime) {
        for _ in 0..2_000 {
            runtime.poll_rebuild();
            if runtime.freshness() != HabitabilityScreenFreshness::Recomputing {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
        panic!("habitability screen edit did not finish in time");
    }
}
