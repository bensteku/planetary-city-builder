use super::super::model::{BodyKind, BodyRecord, OrbitalFrameId, OrbitalFrameRecord};
use super::GenerationError;

pub(super) fn stellar_orbital_host_mass_kg(
    planet: &BodyRecord,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<f64, GenerationError> {
    let mass_kg = if let Some(parent_id) = planet.parent {
        stars
            .iter()
            .find(|star| star.id == parent_id && star.kind.is_system_center())
            .map(|star| star.mass_kg)
    } else {
        planet.parent_frame.and_then(|frame_id| {
            frames
                .iter()
                .find(|frame| frame.id == frame_id)
                .map(|frame| frame.mass_kg)
        })
    }
    .ok_or(GenerationError::InvalidDerivedValue(
        "planetary stellar-orbit host mass",
    ))?;
    if !mass_kg.is_finite() || mass_kg <= 0.0 {
        return Err(GenerationError::InvalidDerivedValue(
            "planetary stellar-orbit host mass",
        ));
    }
    Ok(mass_kg)
}

pub(super) fn stellar_orbital_host_luminosity_w(
    planet: &BodyRecord,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> Result<f64, GenerationError> {
    let luminosity_w = if let Some(parent_id) = planet.parent {
        stars
            .iter()
            .find(|star| star.id == parent_id && star.kind.is_system_center())
            .and_then(BodyRecord::emitted_luminosity_w)
            .unwrap_or(0.0)
    } else if let Some(frame_id) = planet.parent_frame {
        frame_luminosity(frame_id, stars, frames)
    } else {
        0.0
    };
    if !luminosity_w.is_finite() || luminosity_w < 0.0 {
        return Err(GenerationError::InvalidDerivedValue(
            "planetary stellar-orbit host luminosity",
        ));
    }
    Ok(luminosity_w)
}

fn frame_luminosity(
    frame_id: OrbitalFrameId,
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
) -> f64 {
    let direct = stars
        .iter()
        .filter(|star| star.parent_frame == Some(frame_id))
        .filter_map(BodyRecord::emitted_luminosity_w)
        .sum::<f64>();
    let nested = frames
        .iter()
        .filter(|frame| frame.parent_frame == Some(frame_id))
        .map(|frame| frame_luminosity(frame.id, stars, frames))
        .sum::<f64>();
    direct + nested
}
