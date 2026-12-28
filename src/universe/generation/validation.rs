use super::super::model::{BodyKind, BodyRecord, OrbitalFrameRecord};
use super::GenerationError;
use super::physical::ensure_positive_finite;

pub(super) fn validate_generated_bodies(
    bodies: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<(), GenerationError> {
    for (index, frame) in frames.iter().enumerate() {
        ensure_positive_finite("orbital-frame mass", frame.mass_kg)?;
        if frame.orbit.is_some_and(|orbit| !orbit.is_valid()) {
            return Err(GenerationError::InvalidDerivedValue("orbital-frame orbit"));
        }
        let mut child_count = 0;
        let mut child_mass_kg = 0.0;
        for body in bodies
            .iter()
            .filter(|body| body.kind.is_system_center() && body.parent_frame == Some(frame.id))
        {
            child_count += 1;
            child_mass_kg += body.mass_kg;
        }
        for child_frame in frames
            .iter()
            .filter(|candidate| candidate.parent_frame == Some(frame.id))
        {
            child_count += 1;
            child_mass_kg += child_frame.mass_kg;
        }
        match (frame.relative_orbit, child_count) {
            (Some(relative_orbit), 2) => {
                if !relative_orbit.is_valid() {
                    return Err(GenerationError::InvalidDerivedValue(
                        "orbital-frame relative orbit",
                    ));
                }
                ensure_positive_finite(
                    "orbital-frame relative period",
                    relative_orbit.period_with_total_mass_s(frame.mass_kg),
                )?;
                let mass_error = (child_mass_kg - frame.mass_kg).abs() / frame.mass_kg;
                if !mass_error.is_finite() || mass_error > 1.0e-12 {
                    return Err(GenerationError::InvalidDerivedValue(
                        "orbital-frame child mass sum",
                    ));
                }
            }
            (None, 0) => {}
            _ => {
                return Err(GenerationError::InvalidDerivedValue(
                    "orbital-frame child pair",
                ));
            }
        }
        if let Some(parent_id) = frame.parent_frame {
            let parent = frames[..index]
                .iter()
                .find(|candidate| candidate.id == parent_id)
                .ok_or(GenerationError::InvalidDerivedValue("orbital-frame parent"))?;
            let orbit = frame
                .orbit
                .ok_or(GenerationError::InvalidDerivedValue("orbital-frame orbit"))?;
            ensure_positive_finite(
                "orbital-frame period",
                orbit.period_with_total_mass_s(parent.mass_kg),
            )?;
        } else if frame.orbit.is_some() {
            return Err(GenerationError::InvalidDerivedValue(
                "root orbital-frame orbit",
            ));
        }
    }

    for body in bodies {
        ensure_positive_finite("body mass", body.mass_kg)?;
        ensure_positive_finite("body radius", body.radius_m)?;
        ensure_positive_finite("surface gravity", body.surface_gravity_m_s2())?;
        if !body.spin.is_valid() {
            return Err(GenerationError::InvalidDerivedValue("body spin"));
        }
        match (body.kind, body.ring_generation.as_ref()) {
            (BodyKind::GasGiant, Some(outcome)) => {
                super::ring_validation::validate_ring_generation(body, outcome)?;
            }
            (BodyKind::GasGiant, None) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "gas giant ring generation outcome",
                ));
            }
            (_, Some(_)) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "ring generation on non-gas-giant body",
                ));
            }
            (_, None) => {}
        }
        match (body.kind, body.minor_body_shape) {
            (BodyKind::MinorMoon, Some(descriptor)) if descriptor.is_valid() => {}
            (BodyKind::MinorMoon, _) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "minor-body shape descriptor",
                ));
            }
            (_, Some(_)) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "minor-body shape on non-minor body",
                ));
            }
            (_, None) => {}
        }
        match (body.kind, body.minor_moon_properties) {
            (BodyKind::MinorMoon, Some(_)) => {}
            (BodyKind::MinorMoon, None) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "minor-moon physical and orbital attributes",
                ));
            }
            (_, Some(_)) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "minor-moon attributes on non-minor body",
                ));
            }
            (_, None) => {}
        }
        if body.kind.has_intrinsic_luminosity() {
            ensure_positive_finite("stellar luminosity", body.luminosity_w.unwrap_or(f64::NAN))?;
        } else if body.luminosity_w.is_some() {
            return Err(GenerationError::InvalidDerivedValue("non-star luminosity"));
        }
        if matches!(body.kind, BodyKind::NeutronStar | BodyKind::BlackHole) {
            if body.accretion_disk.is_some_and(|disk| !disk.is_valid())
                || (body.kind == BodyKind::BlackHole
                    && ((body.radius_m
                        - super::super::model::black_hole_event_horizon_radius_m(body.mass_kg))
                    .abs()
                        > body.radius_m.abs().max(1.0) * 1.0e-12
                        || body.spin.angular_speed_rad_s != 0.0))
            {
                return Err(GenerationError::InvalidDerivedValue(
                    "compact-object radius, spin, or accretion-disk state",
                ));
            }
        } else if body.accretion_disk.is_some() {
            return Err(GenerationError::InvalidDerivedValue(
                "accretion-disk state on unsupported body kind",
            ));
        }
        if let Some(orbit) = body.orbit {
            if !orbit.is_valid() {
                return Err(GenerationError::InvalidDerivedValue("body orbit"));
            }
            ensure_positive_finite("semi-major axis", orbit.semi_major_axis_m)?;
            let period_s = match (body.parent, body.parent_frame) {
                (Some(parent_id), None) => {
                    let parent_mass_kg = bodies
                        .iter()
                        .find(|parent| parent.id == parent_id)
                        .map(|parent| parent.mass_kg)
                        .ok_or(GenerationError::InvalidDerivedValue("orbit parent mass"))?;
                    orbit.period_s(parent_mass_kg, body.mass_kg)
                }
                (None, Some(frame_id)) => {
                    let total_mass_kg = frames
                        .iter()
                        .find(|frame| frame.id == frame_id)
                        .map(|frame| {
                            frame.mass_kg
                                + if body.kind.is_system_center() {
                                    0.0
                                } else {
                                    body.mass_kg
                                }
                        })
                        .ok_or(GenerationError::InvalidDerivedValue("orbit frame mass"))?;
                    orbit.period_with_total_mass_s(total_mass_kg)
                }
                _ => return Err(GenerationError::InvalidDerivedValue("orbit parent")),
            };
            ensure_positive_finite("orbital period", period_s)?;
        } else if body.parent.is_some() || body.parent_frame.is_some() {
            return Err(GenerationError::InvalidDerivedValue(
                "body parent without orbit",
            ));
        }
        match (body.kind, body.major_moon_population) {
            (BodyKind::RockyPlanet | BodyKind::GasGiant, Some(population))
                if population.is_valid() =>
            {
                let generated_moons = bodies.iter().filter(|candidate| {
                    candidate.parent == Some(body.id)
                        && matches!(candidate.kind, BodyKind::RockyMoon | BodyKind::IcyMoon)
                });
                let mut generated_count = 0_u8;
                let mut generated_mass_kg = 0.0;
                for moon in generated_moons {
                    generated_count += 1;
                    generated_mass_kg += moon.mass_kg;
                }
                let mass_error = (generated_mass_kg - population.generated_mass_kg).abs()
                    / population.budget_kg.max(1.0);
                if generated_count != population.generated_count
                    || !mass_error.is_finite()
                    || mass_error > 1.0e-12
                {
                    return Err(GenerationError::InvalidDerivedValue(
                        "major-moon budget accounting",
                    ));
                }
            }
            (BodyKind::RockyPlanet | BodyKind::GasGiant, _) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "major-moon population outcome",
                ));
            }
            (_, Some(_)) => {
                return Err(GenerationError::InvalidDerivedValue(
                    "major-moon outcome on non-planet body",
                ));
            }
            (_, None) => {}
        }
    }
    Ok(())
}
