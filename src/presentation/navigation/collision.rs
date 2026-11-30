use bevy::prelude::Vec3;

use super::picking::PickCandidate;

const CAMERA_COLLISION_RADIUS_MARGIN: f32 = 1.02;
const CAMERA_COLLISION_MIN_MARGIN: f32 = 1.0e-5;

fn collision_radius(body_radius: f32) -> f32 {
    (body_radius * CAMERA_COLLISION_RADIUS_MARGIN).max(body_radius + CAMERA_COLLISION_MIN_MARGIN)
}

fn first_sphere_hit(
    origin: Vec3,
    delta: Vec3,
    candidates: impl Iterator<Item = PickCandidate>,
) -> Option<(f32, Vec3, f32)> {
    let a = delta.length_squared();
    if a <= 1.0e-12 {
        return None;
    }

    candidates
        .filter_map(|candidate| {
            if !candidate.radius.is_finite() || candidate.radius <= 0.0 {
                return None;
            }
            let radius = collision_radius(candidate.radius);
            let offset = origin - candidate.center;
            let c = offset.length_squared() - radius * radius;
            let b = offset.dot(delta);
            if b >= 0.0 {
                return None;
            }
            let discriminant = b * b - a * c;
            if discriminant < 0.0 {
                return None;
            }
            let fraction = (-b - discriminant.sqrt()) / a;
            (0.0..=1.0)
                .contains(&fraction)
                .then_some((fraction, candidate.center, radius))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
}

/// Stop camera dolly motion at the first body surface along the path.
pub(super) fn clip_camera_motion(
    origin: Vec3,
    delta: Vec3,
    candidates: impl Iterator<Item = PickCandidate> + Clone,
) -> Vec3 {
    let Some((fraction, _, _)) = first_sphere_hit(origin, delta, candidates) else {
        return delta;
    };
    let backoff = (1.0e-4 / delta.length()).min(fraction);
    delta * (fraction - backoff).max(0.0)
}

/// Resolve a pan against body spheres and slide the remaining movement along surfaces.
pub(super) fn move_camera_with_slide(
    mut position: Vec3,
    mut remaining: Vec3,
    candidates: impl Iterator<Item = PickCandidate> + Clone,
) -> Vec3 {
    for _ in 0..4 {
        let Some((fraction, center, _)) = first_sphere_hit(position, remaining, candidates.clone())
        else {
            return position + remaining;
        };
        let backoff = (1.0e-4 / remaining.length()).min(fraction);
        let safe_fraction = (fraction - backoff).max(0.0);
        position += remaining * safe_fraction;
        remaining *= 1.0 - safe_fraction;
        let normal = (position - center).try_normalize().unwrap_or(Vec3::Z);
        let inward_amount = remaining.dot(normal).min(0.0);
        remaining -= normal * inward_amount;
        if remaining.length_squared() <= 1.0e-12 {
            break;
        }
    }
    position
}
