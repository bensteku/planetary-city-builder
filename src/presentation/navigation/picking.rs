use bevy::prelude::Vec3;

use crate::universe::BodyId;

/// Logical-pixel expansion used for both click selection and center-screen zoom targeting.
pub(crate) const BODY_PICK_TOLERANCE_PIXELS: f32 = 8.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PickRay {
    /// Origin in render-local system-scene display units.
    pub(crate) origin: Vec3,
    pub(crate) direction: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PickCandidate {
    pub(crate) body_id: BodyId,
    /// Center in the same render-local frame as `PickRay::origin`.
    pub(crate) center: Vec3,
    pub(crate) radius: f32,
}

/// Select exact ray intersections first, then use a small screen-space target expansion.
pub(crate) fn pick_body(
    ray: PickRay,
    candidates: impl Iterator<Item = PickCandidate> + Clone,
    viewport_height: f32,
    vertical_fov_rad: f32,
    tolerance_pixels: f32,
) -> Option<BodyId> {
    let direction = ray.direction.try_normalize()?;
    let nearest_exact = candidates.clone().fold(None, |best, candidate| {
        match ray_sphere_entry(ray.origin, direction, candidate.center, candidate.radius) {
            Some(distance) => Some(select_nearer(best, (distance, candidate.body_id))),
            None => best,
        }
    });
    if let Some((_, body_id)) = nearest_exact {
        return Some(body_id);
    }

    if viewport_height <= 0.0
        || !viewport_height.is_finite()
        || !vertical_fov_rad.is_finite()
        || !(0.0..std::f32::consts::PI).contains(&vertical_fov_rad)
        || tolerance_pixels <= 0.0
    {
        return None;
    }
    let world_units_per_pixel = 2.0 * (vertical_fov_rad * 0.5).tan() / viewport_height;
    if !world_units_per_pixel.is_finite() || world_units_per_pixel <= 0.0 {
        return None;
    }

    candidates
        .fold(None, |best, candidate| {
            let to_center = candidate.center - ray.origin;
            let along_ray = to_center.dot(direction);
            if along_ray <= 0.0 {
                return best;
            }
            let perpendicular_distance = (to_center - direction * along_ray).length();
            let units_per_pixel_at_depth = world_units_per_pixel * along_ray;
            let expanded_radius = candidate.radius + tolerance_pixels * units_per_pixel_at_depth;
            if perpendicular_distance > expanded_radius {
                return best;
            }

            let normalized_screen_distance = perpendicular_distance / units_per_pixel_at_depth;
            let entry_distance = (along_ray
                - (expanded_radius.powi(2) - perpendicular_distance.powi(2)).sqrt())
            .max(0.0);
            let candidate = (
                normalized_screen_distance,
                entry_distance,
                candidate.body_id,
            );
            Some(match best {
                Some(current) if compare_pick_fallback(current, candidate).is_le() => current,
                _ => candidate,
            })
        })
        .map(|(_, _, body_id)| body_id)
}

fn ray_sphere_entry(origin: Vec3, direction: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let offset = origin - center;
    let projection = offset.dot(direction);
    let discriminant = projection.powi(2) - (offset.length_squared() - radius.powi(2));
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let near = -projection - root;
    let far = -projection + root;
    if near >= 0.0 {
        Some(near)
    } else if far >= 0.0 {
        Some(0.0)
    } else {
        None
    }
}

fn select_nearer(current: Option<(f32, BodyId)>, candidate: (f32, BodyId)) -> (f32, BodyId) {
    match current {
        Some(current)
            if current.0.total_cmp(&candidate.0).is_lt()
                || (current.0.total_cmp(&candidate.0).is_eq() && current.1 <= candidate.1) =>
        {
            current
        }
        _ => candidate,
    }
}

fn compare_pick_fallback(
    left: (f32, f32, BodyId),
    right: (f32, f32, BodyId),
) -> std::cmp::Ordering {
    left.0
        .total_cmp(&right.0)
        .then_with(|| left.1.total_cmp(&right.1))
        .then_with(|| left.2.cmp(&right.2))
}

#[cfg(test)]
#[path = "picking_tests.rs"]
mod tests;
