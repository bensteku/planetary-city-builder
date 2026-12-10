use super::orbit::orbit_display_offset;
use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, OrbitElements};
use bevy::math::{Mat4, Vec2, Vec3};
use bevy::prelude::UVec2;

const ORBIT_PATH_BASE_SEGMENTS: usize = 64;
const ORBIT_PATH_MAX_SEGMENTS: usize = 2_048;
const ORBIT_PATH_SEGMENTS_PER_BASE: usize = ORBIT_PATH_MAX_SEGMENTS / ORBIT_PATH_BASE_SEGMENTS;
const ORBIT_PATH_MAX_ERROR_PX: f32 = 0.5;

pub(in crate::presentation::scene) fn adaptive_orbit_path_points<F>(
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
    blend: f32,
    clip_from_world: Mat4,
    viewport_size: UVec2,
    to_world_position: F,
    output: &mut Vec<Vec3>,
) where
    F: Fn(Vec3) -> Vec3,
{
    output.clear();
    if output.capacity() < ORBIT_PATH_MAX_SEGMENTS + 1 {
        output.reserve(ORBIT_PATH_MAX_SEGMENTS + 1);
    }

    let viewport_size_px = viewport_size.as_vec2();
    let mut sampler = OrbitPathSampler {
        orbit,
        display_scale,
        body_kind,
        parent_display_radius,
        body_display_radius,
        blend,
        viewport_size_px,
        clip_from_world,
        to_world_position,
    };

    let first = sampler.sample(0.0);
    output.push(first.world_position);
    let mut start = first;
    for segment in 0..ORBIT_PATH_BASE_SEGMENTS {
        let end_anomaly =
            std::f64::consts::TAU * (segment + 1) as f64 / ORBIT_PATH_BASE_SEGMENTS as f64;
        let end = sampler.sample(end_anomaly);
        if viewport_size.x == 0 || viewport_size.y == 0 {
            output.push(end.world_position);
        } else {
            sampler.append_interval(start, end, ORBIT_PATH_SEGMENTS_PER_BASE, output);
        }
        start = end;
    }
}

struct OrbitPathSampler<F> {
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
    blend: f32,
    viewport_size_px: Vec2,
    clip_from_world: Mat4,
    to_world_position: F,
}

#[derive(Clone, Copy)]
struct OrbitPathSample {
    mean_anomaly_rad: f64,
    world_position: Vec3,
    projected: Option<ProjectedOrbitPoint>,
}

#[derive(Clone, Copy)]
struct ProjectedOrbitPoint {
    position_px: Vec2,
    depth: f32,
}

impl<F> OrbitPathSampler<F>
where
    F: Fn(Vec3) -> Vec3,
{
    fn sample(&self, mean_anomaly_rad: f64) -> OrbitPathSample {
        let offset = orbit_display_offset(
            self.orbit,
            mean_anomaly_rad,
            self.display_scale,
            self.body_kind,
            self.parent_display_radius,
            self.body_display_radius,
            self.blend,
        );
        let world_position = (self.to_world_position)(offset);
        let projected = self.project(world_position);
        OrbitPathSample {
            mean_anomaly_rad,
            world_position,
            projected,
        }
    }

    fn project(&self, world_position: Vec3) -> Option<ProjectedOrbitPoint> {
        let ndc = self.clip_from_world.project_point3(world_position);
        if !ndc.is_finite() {
            return None;
        }

        Some(ProjectedOrbitPoint {
            position_px: Vec2::new(
                (ndc.x * 0.5 + 0.5) * self.viewport_size_px.x,
                (0.5 - ndc.y * 0.5) * self.viewport_size_px.y,
            ),
            depth: ndc.z,
        })
    }

    fn append_interval(
        &mut self,
        start: OrbitPathSample,
        end: OrbitPathSample,
        segment_budget: usize,
        output: &mut Vec<Vec3>,
    ) {
        if segment_budget <= 1 {
            output.push(end.world_position);
            return;
        }

        let midpoint = self.sample((start.mean_anomaly_rad + end.mean_anomaly_rad) * 0.5);
        if !self.needs_refinement(start, midpoint, end) {
            output.push(end.world_position);
            return;
        }

        let left_budget = segment_budget / 2;
        let right_budget = segment_budget - left_budget;
        self.append_interval(start, midpoint, left_budget, output);
        self.append_interval(midpoint, end, right_budget, output);
    }

    fn needs_refinement(
        &self,
        start: OrbitPathSample,
        midpoint: OrbitPathSample,
        end: OrbitPathSample,
    ) -> bool {
        let (Some(start), Some(midpoint), Some(end)) =
            (start.projected, midpoint.projected, end.projected)
        else {
            return start.projected.is_some()
                || midpoint.projected.is_some()
                || end.projected.is_some();
        };

        let start_region = depth_region(start.depth);
        let midpoint_region = depth_region(midpoint.depth);
        let end_region = depth_region(end.depth);
        if start_region != midpoint_region || midpoint_region != end_region {
            return true;
        }
        if start_region != 0 {
            return false;
        }

        point_to_segment_distance(midpoint.position_px, start.position_px, end.position_px)
            > ORBIT_PATH_MAX_ERROR_PX
    }
}

fn depth_region(depth: f32) -> i8 {
    if depth < 0.0 {
        -1
    } else if depth > 1.0 {
        1
    } else {
        0
    }
}

fn point_to_segment_distance(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    let chord = end - start;
    let chord_length_squared = chord.length_squared();
    let fraction = if chord_length_squared > f32::EPSILON {
        ((point - start).dot(chord) / chord_length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    point.distance(start + chord * fraction)
}
