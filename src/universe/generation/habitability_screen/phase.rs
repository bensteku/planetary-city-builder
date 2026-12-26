use super::super::super::model::{BodyRecord, OrbitalFrameId, OrbitalFrameRecord};
use super::super::super::orbit::OrbitalPosition;
use super::{FamilyCenter, HabitabilityScreenGenerationError};

pub(super) struct PhaseSnapshot {
    pub(super) frames: Vec<OrbitalPosition>,
    pub(super) stars: Vec<OrbitalPosition>,
}

impl PhaseSnapshot {
    pub(super) fn family_center(&self, center: FamilyCenter) -> Option<OrbitalPosition> {
        match center {
            FamilyCenter::Star(index) => self.stars.get(index).copied(),
            FamilyCenter::Frame(index) => self.frames.get(index).copied(),
        }
    }
}

pub(super) fn evaluate_phase_ensemble(
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    sample_count: u16,
) -> Result<Vec<PhaseSnapshot>, HabitabilityScreenGenerationError> {
    let moving_frames = moving_frame_indices(frames);
    let mut samples = Vec::with_capacity(usize::from(sample_count));
    let mut phase_fractions = vec![0.0; moving_frames.len()];

    for sample_index in 0..sample_count {
        for (dimension, phase_fraction) in phase_fractions.iter_mut().enumerate() {
            *phase_fraction = if dimension == 0 {
                // A stratified first coordinate makes the one-dimensional binary orbit average
                // visit every equal-width mean-anomaly interval exactly once.
                (f64::from(sample_index) + 0.5) / f64::from(sample_count)
            } else {
                // Remaining coordinates use prime-base radical inverses for low discrepancy.
                radical_inverse(
                    usize::from(sample_index) + 1,
                    prime_for_dimension(dimension - 1),
                )
            };
        }
        samples.push(evaluate_phase_configuration(
            stars,
            frames,
            &moving_frames,
            &phase_fractions,
        )?);
    }
    Ok(samples)
}

/// Samples every combination of uniform mean-anomaly coordinates for a bounded phase lattice.
/// The maximum supported three-star hierarchy has two independent stellar phase dimensions.
pub(super) fn evaluate_phase_lattice(
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    samples_per_orbit: u16,
) -> Result<Vec<PhaseSnapshot>, HabitabilityScreenGenerationError> {
    let moving_frames = moving_frame_indices(frames);
    let samples_per_orbit = usize::from(samples_per_orbit);
    if samples_per_orbit == 0 {
        return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
    }
    let total_samples =
        (0..moving_frames.len()).fold(1_usize, |count, _| count.saturating_mul(samples_per_orbit));
    let mut samples = Vec::with_capacity(total_samples);
    let mut phase_fractions = vec![0.0; moving_frames.len()];

    for lattice_index in 0..total_samples {
        let mut coordinate_index = lattice_index;
        for phase_fraction in &mut phase_fractions {
            let coordinate = coordinate_index % samples_per_orbit;
            coordinate_index /= samples_per_orbit;
            *phase_fraction = (coordinate as f64 + 0.5) / samples_per_orbit as f64;
        }
        samples.push(evaluate_phase_configuration(
            stars,
            frames,
            &moving_frames,
            &phase_fractions,
        )?);
    }
    Ok(samples)
}

fn moving_frame_indices(frames: &[OrbitalFrameRecord]) -> Vec<usize> {
    frames
        .iter()
        .enumerate()
        .filter(|(_, frame)| frame.relative_orbit.is_some())
        .map(|(index, _)| index)
        .collect()
}

fn evaluate_phase_configuration(
    stars: &[BodyRecord],
    frames: &[OrbitalFrameRecord],
    moving_frames: &[usize],
    phase_fractions: &[f64],
) -> Result<PhaseSnapshot, HabitabilityScreenGenerationError> {
    if moving_frames.len() != phase_fractions.len() {
        return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
    }
    // A barycentric pair has one independent phase; all immediate frame and stellar child
    // orbits use that anomaly so split components remain opposite about the barycenter.
    let mut frame_anomalies = vec![None; frames.len()];
    for (&frame_index, &phase_fraction) in moving_frames.iter().zip(phase_fractions) {
        let orbit = frames[frame_index]
            .relative_orbit
            .ok_or(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy)?;
        let offset = std::f64::consts::TAU * phase_fraction;
        frame_anomalies[frame_index] =
            Some((orbit.mean_anomaly_at_epoch_rad + offset).rem_euclid(std::f64::consts::TAU));
    }

    let mut frame_positions = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        let position = match (frame.parent_frame, frame.orbit) {
            (None, None) => OrbitalPosition::ZERO,
            (Some(parent_id), Some(orbit)) => {
                let Some(parent_index) = preceding_frame_index(frames, index, parent_id) else {
                    return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
                };
                let Some(mean_anomaly_rad) = frame_anomalies[parent_index] else {
                    return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
                };
                // Reuse the model's bounded analytic Kepler evaluator at this sampled anomaly.
                frame_positions[parent_index] + orbit.position_at_mean_anomaly(mean_anomaly_rad)?
            }
            _ => return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy),
        };
        frame_positions.push(position);
    }

    let mut star_positions = Vec::with_capacity(stars.len());
    for star in stars {
        let position = match (star.parent_frame, star.orbit) {
            (None, None) => OrbitalPosition::ZERO,
            (Some(parent_id), Some(orbit)) => {
                let Some(parent_index) = frames.iter().position(|frame| frame.id == parent_id)
                else {
                    return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
                };
                let Some(mean_anomaly_rad) = frame_anomalies[parent_index] else {
                    return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy);
                };
                frame_positions[parent_index] + orbit.position_at_mean_anomaly(mean_anomaly_rad)?
            }
            _ => return Err(HabitabilityScreenGenerationError::InvalidOrbitalHierarchy),
        };
        star_positions.push(position);
    }

    Ok(PhaseSnapshot {
        frames: frame_positions,
        stars: star_positions,
    })
}

fn preceding_frame_index(
    frames: &[OrbitalFrameRecord],
    child_index: usize,
    parent_id: OrbitalFrameId,
) -> Option<usize> {
    frames[..child_index]
        .iter()
        .position(|frame| frame.id == parent_id)
}

fn radical_inverse(mut index: usize, base: usize) -> f64 {
    let mut place_value = 1.0 / base as f64;
    let mut value = 0.0;
    while index > 0 {
        value += (index % base) as f64 * place_value;
        index /= base;
        place_value /= base as f64;
    }
    value
}

fn prime_for_dimension(dimension: usize) -> usize {
    let mut found = 0;
    let mut candidate = 2;
    loop {
        if is_prime(candidate) {
            if found == dimension {
                return candidate;
            }
            found += 1;
        }
        candidate += 1;
    }
}

fn is_prime(candidate: usize) -> bool {
    (2..=((candidate as f64).sqrt() as usize)).all(|divisor| !candidate.is_multiple_of(divisor))
}

#[cfg(test)]
mod tests {
    use super::{prime_for_dimension, radical_inverse};

    #[test]
    fn phase_sequence_uses_distinct_low_discrepancy_dimensions() {
        assert_eq!(prime_for_dimension(0), 2);
        assert_eq!(prime_for_dimension(1), 3);
        assert_eq!(radical_inverse(1, 2), 0.5);
        assert_eq!(radical_inverse(2, 2), 0.25);
        assert_eq!(radical_inverse(1, 3), 1.0 / 3.0);
    }
}
