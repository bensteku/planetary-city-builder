use super::super::appearance::{
    MAX_RING_SHADOWS_PER_STAR, MAX_SPHERE_SHADOWS_PER_STAR, StellarShadowUniform,
};
use super::super::stellar_eclipse::{EclipseDisk, disk_visible_fraction};
use crate::universe::MAX_STARS;
use bevy::math::DVec2;
use bevy::prelude::{Vec3, Vec4};

pub(super) fn center_visibility(shadows: &StellarShadowUniform) -> f32 {
    let source_count = (shadows.star_weights.w as usize).min(MAX_STARS as usize);
    let mut visibility = 0.0_f32;
    let mut total_weight = 0.0_f32;
    for source_index in 0..source_count {
        let weight = shadows.star_weights[source_index];
        if weight <= 0.0 {
            continue;
        }
        visibility += weight * source_center_visibility(shadows, source_index);
        total_weight += weight;
    }
    if total_weight > 0.0 {
        (visibility / total_weight).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

pub(super) fn source_center_visibility(shadows: &StellarShadowUniform, source_index: usize) -> f32 {
    if source_index >= (shadows.star_weights.w as usize).min(MAX_STARS as usize) {
        return 1.0;
    }
    let source = shadows.star_offsets[source_index];
    let source_direction = source.truncate().normalize_or_zero();
    let source_distance = source.truncate().length();
    let star_angular_radius = if source_distance > 0.0 {
        (source.w / source_distance).clamp(0.0, 1.0).asin()
    } else {
        0.0
    };
    let mut source_visibility = 1.0_f32;
    for blocker_index in 0..shadows.sphere_counts[source_index] as usize {
        let blocker =
            shadows.sphere_blockers[source_index * MAX_SPHERE_SHADOWS_PER_STAR + blocker_index];
        let to_blocker = blocker.truncate();
        let blocker_distance = to_blocker.length();
        if blocker_distance <= blocker.w || blocker_distance >= source_distance {
            continue;
        }
        let blocker_direction = to_blocker / blocker_distance;
        let separation = source_direction
            .dot(blocker_direction)
            .clamp(-1.0, 1.0)
            .acos();
        let blocker_radius = (blocker.w / blocker_distance).clamp(0.0, 1.0).asin();
        if separation >= star_angular_radius + blocker_radius {
            continue;
        }
        let reference = if source_direction.z.abs() < 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let tangent_x = source_direction.cross(reference).normalize_or_zero();
        let tangent_y = source_direction.cross(tangent_x).normalize_or_zero();
        let tangent = (blocker_direction
            - source_direction * source_direction.dot(blocker_direction))
        .normalize_or_zero();
        let disk = EclipseDisk {
            center: DVec2::new(
                f64::from(tangent.dot(tangent_x) * separation),
                f64::from(tangent.dot(tangent_y) * separation),
            ),
            radius: f64::from(blocker_radius),
        };
        source_visibility *= disk_visible_fraction(f64::from(star_angular_radius), &[disk]) as f32;
    }
    for blocker_index in 0..shadows.ring_counts[source_index] as usize {
        let ring = shadows.ring_blockers[source_index * MAX_RING_SHADOWS_PER_STAR + blocker_index];
        source_visibility *= ring_visibility(Vec3::ZERO, source, ring);
    }
    source_visibility
}

fn ring_visibility(
    surface: Vec3,
    star: Vec4,
    ring: super::super::appearance::StellarRingShadowUniform,
) -> f32 {
    let inner = ring.center_inner_radius.w;
    let outer = ring.normal_outer_radius.w;
    let width = outer - inner;
    if width <= 0.0001 || ring.profile.x <= 0.0 {
        return 1.0;
    }
    let normal = ring.normal_outer_radius.truncate().normalize_or_zero();
    let to_star = star.truncate() - surface;
    let star_distance = to_star.length();
    if star_distance <= 0.0001 {
        return 1.0;
    }
    let direction = to_star / star_distance;
    let incidence = direction.dot(normal);
    if incidence.abs() <= 0.0001 {
        return 1.0;
    }
    let center = ring.center_inner_radius.truncate();
    let distance_to_plane = (center - surface).dot(normal) / incidence;
    if distance_to_plane <= 0.0 || distance_to_plane >= star_distance {
        return 1.0;
    }
    let point = surface + direction * distance_to_plane;
    let radial = (point - center).length();
    let edge_distance = (radial - inner).min(outer - radial);
    let star_distance_at_plane = (star.truncate() - point).length();
    let star_angular_radius = (star.w / star_distance_at_plane.max(0.0001))
        .clamp(0.0, 1.0)
        .asin();
    let footprint = distance_to_plane * star_angular_radius.tan();
    if edge_distance <= -footprint {
        return 1.0;
    }
    let edge_coverage = if footprint > 0.00001 {
        smoothstep(-footprint, footprint, edge_distance)
    } else if edge_distance >= 0.0 {
        1.0
    } else {
        0.0
    };
    let radial_fraction = ((radial - inner) / width).clamp(0.0, 1.0);
    let mut gap_density = 1.0;
    for gap in ring.gaps {
        if gap.w > 0.5 && radial_fraction >= gap.x && radial_fraction <= gap.y {
            gap_density *= gap.z.clamp(0.0, 1.0);
        }
    }
    let optical_depth = ring.profile.x * gap_density;
    let transmission = (-optical_depth / incidence.abs().max(0.075)).exp();
    1.0 - edge_coverage * (1.0 - transmission)
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0).max(1.0e-8)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
