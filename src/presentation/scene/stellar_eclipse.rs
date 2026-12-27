use super::state::PresentationState;
use crate::universe::{BodyRecord, MAX_STARS};
use bevy::math::{DVec2, DVec3};
use bevy::prelude::{Mat4, Query, UVec2, Vec2, Vec3, Vec4};

pub(in crate::presentation) const STAR_POINT_FADE_START_DIAMETER_PX: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EclipseDisk {
    pub(super) center: DVec2,
    pub(super) radius: f64,
}

#[derive(Clone, Copy)]
pub(super) struct CameraEclipseView {
    pub(super) position: Vec3,
    pub(super) forward: Vec3,
    pub(super) clip_from_world: Mat4,
    pub(super) viewport: UVec2,
}

/// Fraction of an unresolved camera-facing stellar cue left after foreground star disks overlap it.
pub(super) fn stellar_point_visibility_from_camera(
    source_body_index: usize,
    source_screen_center: Vec2,
    source_depth: f32,
    presentation: &PresentationState,
    view: CameraEclipseView,
) -> f32 {
    let Some(source) = presentation.bodies.get(source_body_index) else {
        return 1.0;
    };
    let source_radius_px = f64::from(source.projected_diameter_px.max(0.0)) * 0.5;
    if source_radius_px <= 0.0 {
        return 1.0;
    }
    let mut blockers = [EclipseDisk::default(); 2];
    let mut blocker_count = 0;
    for (blocker_index, blocker) in presentation.bodies.iter().enumerate() {
        if blocker_index == source_body_index
            || !blocker.kind.is_system_center()
            || blocker_count == blockers.len()
            || !blocker.projected_diameter_px.is_finite()
            || blocker.projected_diameter_px <= 0.0
            || blocker.projected_diameter_px > STAR_POINT_FADE_START_DIAMETER_PX
        {
            continue;
        }
        let Some(&blocker_center) = presentation.display_positions.get(blocker_index) else {
            continue;
        };
        let blocker_depth = (blocker_center - view.position).dot(view.forward);
        if !blocker_depth.is_finite() || blocker_depth <= 0.0 || blocker_depth >= source_depth {
            continue;
        }
        let blocker_clip = view.clip_from_world * blocker_center.extend(1.0);
        if !blocker_clip.is_finite() || blocker_clip.w <= 0.0 {
            continue;
        }
        let blocker_screen_center = clip_to_screen(blocker_clip, view.viewport);
        if !blocker_screen_center.is_finite() {
            continue;
        }
        blockers[blocker_count] = EclipseDisk {
            center: DVec2::new(
                f64::from(blocker_screen_center.x - source_screen_center.x),
                f64::from(blocker_screen_center.y - source_screen_center.y),
            ),
            radius: f64::from(blocker.projected_diameter_px) * 0.5,
        };
        blocker_count += 1;
    }
    disk_visible_fraction(source_radius_px, &blockers[..blocker_count]) as f32
}

/// Fraction of a stellar source's disk visible from a physical receiver point.
pub(super) fn stellar_source_visibility_fraction(
    source_body_index: usize,
    receiver_position_m: DVec3,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> f64 {
    let Some(source_link) = presentation.bodies.get(source_body_index) else {
        return 1.0;
    };
    if !source_link.kind.is_system_center() {
        return 1.0;
    }
    let Ok(source_record) = body_records.get(source_link.domain_entity) else {
        return 1.0;
    };
    if source_record.emitted_luminosity_w().is_none() {
        return 1.0;
    }
    let Some(&source_position_m) = presentation.physical_positions_m.get(source_body_index) else {
        return 1.0;
    };
    let to_source = source_position_m - receiver_position_m;
    let source_distance_m = to_source.length();
    if !source_distance_m.is_finite() || source_distance_m <= source_record.radius_m.max(0.0) {
        return 1.0;
    }
    let source_direction = to_source / source_distance_m;
    let source_radius = angular_radius(source_record.radius_m, source_distance_m);
    if source_radius <= 0.0 || !source_radius.is_finite() {
        return 1.0;
    }

    let reference_axis = if source_direction.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::Y
    };
    let tangent_x = source_direction.cross(reference_axis).normalize_or_zero();
    let tangent_y = source_direction.cross(tangent_x).normalize_or_zero();
    let mut blockers = [EclipseDisk::default(); MAX_STARS as usize - 1];
    let mut blocker_count = 0;

    for (blocker_index, blocker_link) in presentation.bodies.iter().enumerate() {
        if blocker_index == source_body_index
            || !blocker_link.kind.is_system_center()
            || blocker_count == blockers.len()
        {
            continue;
        }
        let Ok(blocker_record) = body_records.get(blocker_link.domain_entity) else {
            continue;
        };
        let Some(&blocker_position_m) = presentation.physical_positions_m.get(blocker_index) else {
            continue;
        };
        let to_blocker = blocker_position_m - receiver_position_m;
        let blocker_distance_m = to_blocker.length();
        if !blocker_distance_m.is_finite()
            || blocker_distance_m <= blocker_record.radius_m.max(0.0)
            || blocker_distance_m >= source_distance_m
        {
            continue;
        }
        let blocker_direction = to_blocker / blocker_distance_m;
        let direction_dot = source_direction.dot(blocker_direction).clamp(-1.0, 1.0);
        let separation = direction_dot.acos();
        let blocker_radius = angular_radius(blocker_record.radius_m, blocker_distance_m);
        if !separation.is_finite()
            || !blocker_radius.is_finite()
            || separation >= source_radius + blocker_radius
        {
            continue;
        }
        let tangent = blocker_direction - source_direction * direction_dot;
        let tangent = tangent.normalize_or_zero();
        blockers[blocker_count] = EclipseDisk {
            center: DVec2::new(tangent.dot(tangent_x), tangent.dot(tangent_y)) * separation,
            radius: blocker_radius,
        };
        blocker_count += 1;
    }

    disk_visible_fraction(source_radius, &blockers[..blocker_count])
}

pub(super) fn disk_visible_fraction(target_radius: f64, blockers: &[EclipseDisk]) -> f64 {
    if !target_radius.is_finite() || target_radius <= 0.0 || blockers.is_empty() {
        return 1.0;
    }
    let target = EclipseDisk {
        center: DVec2::ZERO,
        radius: target_radius,
    };
    let first = blockers[0];
    let first_overlap = circle_intersection_area(target, first);
    let covered_area = if let Some(&second) = blockers.get(1) {
        first_overlap + circle_intersection_area(target, second)
            - three_circle_intersection_area(target, first, second)
    } else {
        first_overlap
    };
    (1.0 - covered_area.clamp(0.0, std::f64::consts::PI * target_radius.powi(2))
        / (std::f64::consts::PI * target_radius.powi(2)))
    .clamp(0.0, 1.0)
}

fn angular_radius(radius_m: f64, distance_m: f64) -> f64 {
    if !radius_m.is_finite() || radius_m <= 0.0 || !distance_m.is_finite() || distance_m <= 0.0 {
        0.0
    } else {
        (radius_m / distance_m).clamp(0.0, 1.0).asin()
    }
}

fn clip_to_screen(clip_position: Vec4, viewport: UVec2) -> Vec2 {
    let ndc = clip_position.truncate().truncate() / clip_position.w;
    Vec2::new(
        (ndc.x * 0.5 + 0.5) * viewport.x as f32,
        (0.5 - ndc.y * 0.5) * viewport.y as f32,
    )
}

fn circle_intersection_area(left: EclipseDisk, right: EclipseDisk) -> f64 {
    if left.radius <= 0.0 || right.radius <= 0.0 {
        return 0.0;
    }
    let distance = left.center.distance(right.center);
    if !distance.is_finite() || distance >= left.radius + right.radius {
        return 0.0;
    }
    if distance <= (left.radius - right.radius).abs() {
        return std::f64::consts::PI * left.radius.min(right.radius).powi(2);
    }
    let left_angle = ((distance.powi(2) + left.radius.powi(2) - right.radius.powi(2))
        / (2.0 * distance * left.radius))
        .clamp(-1.0, 1.0)
        .acos();
    let right_angle = ((distance.powi(2) + right.radius.powi(2) - left.radius.powi(2))
        / (2.0 * distance * right.radius))
        .clamp(-1.0, 1.0)
        .acos();
    let radicand = (-distance + left.radius + right.radius)
        * (distance + left.radius - right.radius)
        * (distance - left.radius + right.radius)
        * (distance + left.radius + right.radius);
    left.radius.powi(2) * left_angle + right.radius.powi(2) * right_angle
        - 0.5 * radicand.max(0.0).sqrt()
}

fn three_circle_intersection_area(
    first: EclipseDisk,
    second: EclipseDisk,
    third: EclipseDisk,
) -> f64 {
    let circles = [first, second, third];
    if circles.iter().any(|circle| circle.radius <= 0.0) {
        return 0.0;
    }
    for (index, candidate) in circles.iter().copied().enumerate() {
        if circles.iter().enumerate().all(|(other_index, other)| {
            other_index == index
                || candidate.center.distance(other.center) + candidate.radius
                    <= other.radius + 1.0e-12
        }) {
            return std::f64::consts::PI * candidate.radius.powi(2);
        }
    }

    let mut area = 0.0;
    for owner_index in 0..circles.len() {
        let owner = circles[owner_index];
        let mut boundaries = [0.0; 4];
        let mut boundary_count = 0;
        for (other_index, other) in circles.iter().copied().enumerate() {
            if owner_index == other_index {
                continue;
            }
            let delta = other.center - owner.center;
            let distance = delta.length();
            if distance <= 1.0e-12
                || distance >= owner.radius + other.radius
                || distance <= (owner.radius - other.radius).abs()
            {
                continue;
            }
            let direction = delta.y.atan2(delta.x);
            let offset = ((owner.radius.powi(2) + distance.powi(2) - other.radius.powi(2))
                / (2.0 * owner.radius * distance))
                .clamp(-1.0, 1.0)
                .acos();
            boundaries[boundary_count] = (direction - offset).rem_euclid(std::f64::consts::TAU);
            boundaries[boundary_count + 1] = (direction + offset).rem_euclid(std::f64::consts::TAU);
            boundary_count += 2;
        }
        if boundary_count == 0 {
            let point = owner.center + DVec2::new(owner.radius, 0.0);
            if circles.iter().enumerate().all(|(index, other)| {
                index == owner_index
                    || point.distance_squared(other.center) <= other.radius.powi(2) + 1.0e-12
            }) {
                area += arc_area(owner, 0.0, std::f64::consts::TAU);
            }
            continue;
        }
        boundaries[..boundary_count].sort_by(f64::total_cmp);
        let mut unique_count = 0;
        for index in 0..boundary_count {
            if unique_count == 0
                || (boundaries[index] - boundaries[unique_count - 1]).abs() > 1.0e-12
            {
                boundaries[unique_count] = boundaries[index];
                unique_count += 1;
            }
        }
        for index in 0..unique_count {
            let start = boundaries[index];
            let mut end = boundaries[(index + 1) % unique_count];
            if index + 1 == unique_count {
                end += std::f64::consts::TAU;
            }
            let midpoint = (start + end) * 0.5;
            let point = owner.center + DVec2::new(midpoint.cos(), midpoint.sin()) * owner.radius;
            if circles.iter().enumerate().all(|(other_index, other)| {
                other_index == owner_index
                    || point.distance_squared(other.center) <= other.radius.powi(2) + 1.0e-12
            }) {
                area += arc_area(owner, start, end);
            }
        }
    }
    area.clamp(
        0.0,
        circles
            .iter()
            .map(|circle| circle.radius)
            .fold(f64::INFINITY, f64::min)
            .powi(2)
            * std::f64::consts::PI,
    )
}

fn arc_area(circle: EclipseDisk, start: f64, end: f64) -> f64 {
    0.5 * (circle.radius.powi(2) * (end - start)
        + circle.radius * circle.center.x * (end.sin() - start.sin())
        - circle.radius * circle.center.y * (end.cos() - start.cos()))
}
