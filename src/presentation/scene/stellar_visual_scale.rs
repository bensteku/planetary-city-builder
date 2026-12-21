use super::state::PresentationState;
use crate::universe::{
    BodyId, BodyKind, BodyPath, BodyRecord, MAX_STARS, OrbitElements, OrbitalFrameRecord,
};
use bevy::prelude::Query;

#[derive(Clone, Copy)]
struct StarComponent {
    body_id: BodyId,
    frame_index: Option<usize>,
}

pub(super) struct StellarVisualScaleGroups {
    anchor_frames: [Option<usize>; MAX_STARS as usize],
    focused: [bool; MAX_STARS as usize],
}

impl StellarVisualScaleGroups {
    /// Groups stellar components whose full relative orbit fits inside the nearest planet orbit.
    pub(super) fn new(
        presentation: &PresentationState,
        body_records: &Query<&BodyRecord>,
        frame_records: &Query<&OrbitalFrameRecord>,
        focused_body_id: Option<BodyId>,
    ) -> Self {
        let mut stars = [None; MAX_STARS as usize];
        let mut closest_planet_periapsis_m = f64::INFINITY;

        for body_link in &presentation.bodies {
            if body_link.kind != BodyKind::Star
                && !matches!(body_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
            {
                continue;
            }
            let Ok(body) = body_records.get(body_link.domain_entity) else {
                continue;
            };
            if body.kind == BodyKind::Star {
                if let Some(index) = star_index(body.id) {
                    stars[index] = Some(StarComponent {
                        body_id: body.id,
                        frame_index: body_link.parent_frame_index,
                    });
                }
            } else if matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
                && let Some(orbit) = body.orbit
            {
                let periapsis_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
                if periapsis_m.is_finite() && periapsis_m > 0.0 {
                    closest_planet_periapsis_m = closest_planet_periapsis_m.min(periapsis_m);
                }
            }
        }

        let mut component_roots = [0, 1, 2];
        for (first, first_star) in stars.iter().copied().enumerate() {
            let Some(first_star) = first_star else {
                continue;
            };
            for (second, second_star) in stars.iter().copied().enumerate().skip(first + 1) {
                let Some(second_star) = second_star else {
                    continue;
                };
                let Some(separation_orbit) = relative_orbit_between(
                    first_star.frame_index,
                    second_star.frame_index,
                    presentation,
                    frame_records,
                ) else {
                    continue;
                };
                let apastron_m =
                    separation_orbit.semi_major_axis_m * (1.0 + separation_orbit.eccentricity);
                let pair_is_close = if closest_planet_periapsis_m.is_finite() {
                    apastron_m.is_finite() && apastron_m < closest_planet_periapsis_m
                } else {
                    // With no planet orbit to compare against, only couple stars sharing a frame.
                    first_star.frame_index.is_some()
                        && first_star.frame_index == second_star.frame_index
                        && apastron_m.is_finite()
                };
                if pair_is_close {
                    union(&mut component_roots, first, second);
                }
            }
        }

        let mut group_sizes = [0; MAX_STARS as usize];
        for (index, star) in stars.iter().enumerate() {
            if star.is_some() {
                let root = find(&mut component_roots, index);
                group_sizes[root] += 1;
            }
        }

        let mut anchor_frames = [None; MAX_STARS as usize];
        let mut focused = [false; MAX_STARS as usize];
        for (index, star) in stars.iter().copied().enumerate() {
            let Some(star) = star else {
                continue;
            };
            let root = find(&mut component_roots, index);
            if group_sizes[root] < 2 {
                continue;
            }

            let mut anchor = star.frame_index;
            for (member_index, member) in stars.iter().copied().enumerate() {
                let Some(member) = member else {
                    continue;
                };
                if find(&mut component_roots, member_index) != root {
                    continue;
                }
                anchor = lowest_common_frame(anchor, member.frame_index, presentation);
                focused[index] |= focused_body_id == Some(member.body_id);
            }
            anchor_frames[index] = anchor;
        }

        Self {
            anchor_frames,
            focused,
        }
    }

    pub(super) fn group_for(&self, body_id: BodyId) -> Option<(usize, bool)> {
        let index = star_index(body_id)?;
        let anchor_index = self.anchor_frames[index]?;
        Some((anchor_index, self.focused[index]))
    }
}

fn star_index(body_id: BodyId) -> Option<usize> {
    let index = match body_id.path {
        BodyPath::Star => Some(0),
        BodyPath::StarCompanion { index } => Some(index as usize),
        BodyPath::Planet { .. } | BodyPath::Moon { .. } | BodyPath::MinorMoon { .. } => None,
    }?;
    (index < MAX_STARS as usize).then_some(index)
}

fn relative_orbit_between(
    first_frame: Option<usize>,
    second_frame: Option<usize>,
    presentation: &PresentationState,
    frame_records: &Query<&OrbitalFrameRecord>,
) -> Option<OrbitElements> {
    let first_frame = first_frame?;
    let mut candidate = Some(first_frame);
    while let Some(frame_index) = candidate {
        if is_ancestor(frame_index, second_frame?, presentation) {
            let frame_link = presentation.frames.get(frame_index)?;
            return frame_records
                .get(frame_link.domain_entity)
                .ok()?
                .relative_orbit;
        }
        candidate = presentation.frames.get(frame_index)?.parent_frame_index;
    }
    None
}

fn is_ancestor(
    ancestor_index: usize,
    mut frame_index: usize,
    presentation: &PresentationState,
) -> bool {
    loop {
        if ancestor_index == frame_index {
            return true;
        }
        let Some(parent_index) = presentation
            .frames
            .get(frame_index)
            .and_then(|frame| frame.parent_frame_index)
        else {
            return false;
        };
        frame_index = parent_index;
    }
}

fn lowest_common_frame(
    first_frame: Option<usize>,
    second_frame: Option<usize>,
    presentation: &PresentationState,
) -> Option<usize> {
    let mut candidate = first_frame?;
    loop {
        if is_ancestor(candidate, second_frame?, presentation) {
            return Some(candidate);
        }
        candidate = presentation.frames.get(candidate)?.parent_frame_index?;
    }
}

fn find(roots: &mut [usize; MAX_STARS as usize], mut index: usize) -> usize {
    while roots[index] != index {
        roots[index] = roots[roots[index]];
        index = roots[index];
    }
    index
}

fn union(roots: &mut [usize; MAX_STARS as usize], first: usize, second: usize) {
    let first_root = find(roots, first);
    let second_root = find(roots, second);
    if first_root != second_root {
        roots[second_root] = first_root;
    }
}
