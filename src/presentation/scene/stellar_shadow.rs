mod math;
use math::center_visibility;

use super::{
    appearance::{
        MAX_RING_SHADOWS_PER_STAR, MAX_SPHERE_SHADOWS_PER_STAR, StellarRingShadowUniform,
        StellarShadowUniform, presentation_illumination_luminosity_w,
    },
    state::PresentationState,
};
use crate::universe::{BodyRecord, MAX_STARS, RingGenerationOutcome};
use bevy::math::DVec3;
use bevy::prelude::{Query, Res, ResMut, Resource, UVec4, Vec4};

const BVH_LEAF_CAPACITY: usize = 8;

pub(super) fn source_center_visibility(shadows: &StellarShadowUniform, source_index: usize) -> f32 {
    math::source_center_visibility(shadows, source_index)
}

#[derive(Clone, Copy)]
struct RingData {
    inner_radius: f64,
    outer_radius: f64,
    normal: DVec3,
    optical_depth: f32,
    seed: UVec4,
    gaps: [Vec4; 4],
}

#[derive(Clone, Copy)]
enum OccluderKind {
    Sphere,
    Ring(RingData),
}

#[derive(Clone, Copy)]
struct Occluder {
    body_index: usize,
    center: DVec3,
    bound_radius: f64,
    kind: OccluderKind,
}

#[derive(Clone, Copy)]
struct StarSource {
    body_index: usize,
    center_display: DVec3,
    radius_display: f64,
    center_physical_m: DVec3,
    luminosity_w: f64,
}

#[derive(Clone, Copy, Default)]
struct Bounds {
    min: DVec3,
    max: DVec3,
}

impl Bounds {
    fn from_occluder(occluder: Occluder) -> Self {
        let radius = DVec3::splat(occluder.bound_radius);
        Self {
            min: occluder.center - radius,
            max: occluder.center + radius,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.min.cmple(other.max).all() && self.max.cmpge(other.min).all()
    }

    fn center(self) -> DVec3 {
        (self.min + self.max) * 0.5
    }
}

#[derive(Clone, Copy, Default)]
struct BvhNode {
    bounds: Bounds,
    left: Option<usize>,
    right: Option<usize>,
    start: usize,
    end: usize,
}

#[derive(Resource, Default)]
pub(super) struct StellarShadowIndex {
    occluders: Vec<Occluder>,
    order: Vec<usize>,
    nodes: Vec<BvhNode>,
    stars: Vec<StarSource>,
    ring_outer_radii: Vec<f64>,
}

pub(super) fn rebuild_stellar_shadow_index(
    mut index: ResMut<StellarShadowIndex>,
    presentation: Res<PresentationState>,
    body_records: Query<&BodyRecord>,
) {
    index.rebuild(&presentation, &body_records);
}

impl StellarShadowIndex {
    fn rebuild(&mut self, presentation: &PresentationState, body_records: &Query<&BodyRecord>) {
        self.occluders.clear();
        self.stars.clear();
        self.ring_outer_radii.resize(presentation.bodies.len(), 0.0);
        self.ring_outer_radii.fill(0.0);
        for (body_index, link) in presentation.bodies.iter().enumerate() {
            let Some(center) = presentation
                .system_display_positions
                .get(body_index)
                .copied()
            else {
                continue;
            };
            let Some(radius_display) = presentation.display_radii.get(body_index).copied() else {
                continue;
            };
            if !radius_display.is_finite() || radius_display <= 0.0 {
                continue;
            }
            let Ok(body) = body_records.get(link.domain_entity) else {
                continue;
            };
            self.occluders.push(Occluder {
                body_index,
                center,
                bound_radius: f64::from(radius_display),
                kind: OccluderKind::Sphere,
            });
            if link.kind.is_system_center()
                && let Some(luminosity_w) = presentation_illumination_luminosity_w(body)
            {
                let center_physical_m = presentation.physical_positions_m[body_index];
                self.stars.push(StarSource {
                    body_index,
                    center_display: center,
                    radius_display: f64::from(radius_display),
                    center_physical_m,
                    luminosity_w,
                });
            }
            let Some(RingGenerationOutcome::Generated { profile, .. }) =
                body.ring_generation.as_ref()
            else {
                continue;
            };
            let host_radius_m = body.radius_m;
            if !host_radius_m.is_finite() || host_radius_m <= 0.0 {
                continue;
            }
            let inner_radius = profile.inner_radius_m / host_radius_m * f64::from(radius_display);
            let outer_radius = profile.outer_radius_m / host_radius_m * f64::from(radius_display);
            if !inner_radius.is_finite()
                || !outer_radius.is_finite()
                || inner_radius < 0.0
                || outer_radius <= inner_radius
            {
                continue;
            }
            let mut gaps = [Vec4::ZERO; 4];
            for (target, gap) in gaps.iter_mut().zip(profile.gaps.iter().take(4)) {
                *target = Vec4::new(
                    gap.inner_fraction,
                    gap.outer_fraction,
                    gap.residual_optical_depth,
                    1.0,
                );
            }
            let ring_data = RingData {
                inner_radius,
                outer_radius,
                normal: DVec3::from_array(body.spin.pole_system).normalize_or_zero(),
                optical_depth: profile.normal_optical_depth.max(0.0),
                seed: UVec4::new(
                    profile.seed as u32,
                    (profile.seed >> 32) as u32,
                    profile.version,
                    0,
                ),
                gaps,
            };
            self.ring_outer_radii[body_index] = outer_radius;
            self.occluders.push(Occluder {
                body_index,
                center,
                bound_radius: outer_radius,
                kind: OccluderKind::Ring(ring_data),
            });
        }
        self.order.clear();
        self.order.extend(0..self.occluders.len());
        self.nodes.clear();
        if !self.order.is_empty() {
            self.build_node(0, self.order.len());
        }
    }

    fn build_node(&mut self, start: usize, end: usize) -> usize {
        let node_index = self.nodes.len();
        let mut bounds = Bounds::from_occluder(self.occluders[self.order[start]]);
        for ordered_index in start + 1..end {
            bounds = bounds.union(Bounds::from_occluder(
                self.occluders[self.order[ordered_index]],
            ));
        }
        self.nodes.push(BvhNode {
            bounds,
            start,
            end,
            ..Default::default()
        });
        if end - start <= BVH_LEAF_CAPACITY {
            return node_index;
        }

        let extent = bounds.max - bounds.min;
        let axis = if extent.x >= extent.y && extent.x >= extent.z {
            0
        } else if extent.y >= extent.z {
            1
        } else {
            2
        };
        self.order[start..end].sort_unstable_by(|left, right| {
            Bounds::from_occluder(self.occluders[*left]).center()[axis]
                .total_cmp(&Bounds::from_occluder(self.occluders[*right]).center()[axis])
        });
        let middle = start + (end - start) / 2;
        let left = self.build_node(start, middle);
        let right = self.build_node(middle, end);
        self.nodes[node_index].left = Some(left);
        self.nodes[node_index].right = Some(right);
        node_index
    }

    fn query<F: FnMut(usize)>(&self, bounds: Bounds, mut visit: F) {
        if !self.nodes.is_empty() {
            self.query_node(0, bounds, &mut visit);
        }
    }

    fn query_node<F: FnMut(usize)>(&self, node_index: usize, bounds: Bounds, visit: &mut F) {
        let node = &self.nodes[node_index];
        if !node.bounds.overlaps(bounds) {
            return;
        }
        if let (Some(left), Some(right)) = (node.left, node.right) {
            self.query_node(left, bounds, visit);
            self.query_node(right, bounds, visit);
        } else {
            for occluder_index in self.order[node.start..node.end].iter().copied() {
                visit(occluder_index);
            }
        }
    }

    pub(super) fn uniform_for_receiver(
        &self,
        receiver_index: usize,
        receiver_is_ring: bool,
        presentation: &PresentationState,
    ) -> (StellarShadowUniform, f32) {
        let mut uniform = StellarShadowUniform::default();
        let Some(&receiver_center) = presentation.system_display_positions.get(receiver_index)
        else {
            return (uniform, 1.0);
        };
        let Some(&receiver_display_center) = presentation.display_positions.get(receiver_index)
        else {
            return (uniform, 1.0);
        };
        let Some(receiver_radius) = presentation.display_radii.get(receiver_index).copied() else {
            return (uniform, 1.0);
        };
        if !receiver_radius.is_finite() || receiver_radius <= 0.0 {
            return (uniform, 1.0);
        }
        uniform.receiver_center_radius = receiver_display_center.extend(receiver_radius);
        let receiver_extent = if receiver_is_ring {
            self.ring_outer_radii
                .get(receiver_index)
                .copied()
                .filter(|radius| radius.is_finite() && *radius > 0.0)
                .unwrap_or(f64::from(receiver_radius))
        } else {
            f64::from(receiver_radius)
        };

        let mut flux_logs = [f64::NEG_INFINITY; MAX_STARS as usize];
        let source_count = self.stars.len().min(MAX_STARS as usize);
        for (source_index, source) in self.stars.iter().take(source_count).enumerate() {
            let source_offset =
                (source.center_display - receiver_center) / f64::from(receiver_radius);
            uniform.star_offsets[source_index] = source_offset
                .as_vec3()
                .extend((source.radius_display / f64::from(receiver_radius)) as f32);
            let physical_distance = presentation
                .physical_positions_m
                .get(receiver_index)
                .map_or(f64::NAN, |position| {
                    position.distance(source.center_physical_m)
                });
            if physical_distance.is_finite()
                && physical_distance > 0.0
                && source.luminosity_w.is_finite()
                && source.luminosity_w > 0.0
            {
                flux_logs[source_index] = source.luminosity_w.ln() - 2.0 * physical_distance.ln();
            }

            let mut sphere_candidates = [None; MAX_SPHERE_SHADOWS_PER_STAR];
            let mut ring_candidates = [None; MAX_RING_SHADOWS_PER_STAR];
            self.find_candidates(
                receiver_index,
                receiver_is_ring,
                receiver_center,
                receiver_extent,
                source,
                &mut |candidate| match candidate.occluder.kind {
                    OccluderKind::Sphere => keep_top(&mut sphere_candidates, candidate),
                    OccluderKind::Ring(_) => keep_top(&mut ring_candidates, candidate),
                },
            );
            let sphere_count = sphere_candidates.iter().flatten().count();
            for (slot, candidate) in sphere_candidates.into_iter().flatten().enumerate() {
                uniform.sphere_blockers[source_index * MAX_SPHERE_SHADOWS_PER_STAR + slot] =
                    ((candidate.occluder.center - receiver_center) / f64::from(receiver_radius))
                        .as_vec3()
                        .extend(
                            (candidate.occluder.bound_radius / f64::from(receiver_radius)) as f32,
                        );
            }
            let ring_count = ring_candidates.iter().flatten().count();
            for (slot, candidate) in ring_candidates.into_iter().flatten().enumerate() {
                if let OccluderKind::Ring(ring) = candidate.occluder.kind {
                    uniform.ring_blockers[source_index * MAX_RING_SHADOWS_PER_STAR + slot] =
                        ring_uniform(
                            ring,
                            candidate.occluder.center,
                            receiver_center,
                            receiver_radius,
                        );
                }
            }
            uniform.sphere_counts[source_index] = sphere_count as u32;
            uniform.ring_counts[source_index] = ring_count as u32;
        }

        let max_log_flux = flux_logs[..source_count]
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let mut weights = [0.0_f32; MAX_STARS as usize];
        if max_log_flux.is_finite() {
            for index in 0..source_count {
                if flux_logs[index].is_finite() {
                    weights[index] = (flux_logs[index] - max_log_flux).exp() as f32;
                }
            }
        }
        let flux_sum = weights.iter().sum::<f32>();
        if flux_sum > 0.0 && flux_sum.is_finite() {
            for weight in &mut weights {
                *weight /= flux_sum;
            }
        }
        uniform.star_weights = Vec4::new(weights[0], weights[1], weights[2], source_count as f32);
        let center_visibility = center_visibility(&uniform);
        (uniform, center_visibility)
    }

    fn find_candidates(
        &self,
        receiver_index: usize,
        receiver_is_ring: bool,
        receiver_center: DVec3,
        receiver_extent: f64,
        source: &StarSource,
        visit: &mut impl FnMut(RankedCandidate),
    ) {
        let to_source = source.center_display - receiver_center;
        let distance = to_source.length();
        if !distance.is_finite() || distance <= 0.0 {
            return;
        }
        let direction = to_source / distance;
        let expansion = receiver_extent.max(source.radius_display);
        let radius = DVec3::splat(expansion);
        let query_bounds = Bounds {
            min: receiver_center.min(source.center_display) - radius,
            max: receiver_center.max(source.center_display) + radius,
        };
        self.query(query_bounds, |occluder_index| {
            let occluder = self.occluders[occluder_index];
            if occluder.body_index == source.body_index
                || (occluder.body_index == receiver_index
                    && (matches!(occluder.kind, OccluderKind::Sphere) != receiver_is_ring))
            {
                return;
            }
            let offset = occluder.center - receiver_center;
            let along = offset.dot(direction);
            if along <= 0.0 || along >= distance {
                return;
            }
            let along_fraction = along / distance;
            let receiver_cone_radius =
                receiver_extent * (1.0 - along_fraction) + source.radius_display * along_fraction;
            let perpendicular = (offset - direction * along).length();
            if perpendicular > occluder.bound_radius + receiver_cone_radius {
                return;
            }
            visit(RankedCandidate {
                occluder,
                score: occluder.bound_radius / along.max(receiver_extent * 0.01).max(1.0e-12),
            });
        });
    }
}

fn keep_top<const N: usize>(slots: &mut [Option<RankedCandidate>; N], candidate: RankedCandidate) {
    let Some(insert_at) = slots
        .iter()
        .position(|slot| slot.is_none_or(|current| candidate.score > current.score))
    else {
        return;
    };
    for index in (insert_at + 1..N).rev() {
        slots[index] = slots[index - 1];
    }
    slots[insert_at] = Some(candidate);
}

#[derive(Clone, Copy)]
struct RankedCandidate {
    occluder: Occluder,
    score: f64,
}

fn ring_uniform(
    ring: RingData,
    ring_center: DVec3,
    receiver_center: DVec3,
    receiver_radius: f32,
) -> StellarRingShadowUniform {
    let receiver_radius = f64::from(receiver_radius);
    StellarRingShadowUniform {
        center_inner_radius: ((ring_center - receiver_center) / receiver_radius)
            .as_vec3()
            .extend((ring.inner_radius / receiver_radius) as f32),
        normal_outer_radius: ring
            .normal
            .as_vec3()
            .extend((ring.outer_radius / receiver_radius) as f32),
        profile: Vec4::new(
            ring.optical_depth,
            (ring.inner_radius / ring.outer_radius) as f32,
            0.0,
            0.0,
        ),
        seed: ring.seed,
        gaps: ring.gaps,
    }
}
