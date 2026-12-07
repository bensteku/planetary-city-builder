use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, OrbitElements, OrbitalPosition};
use bevy::math::Vec3;
use bevy::prelude::Color;

const ORBIT_LINE_MIN_SEGMENTS: usize = 64;
const ORBIT_LINE_MAX_SEGMENTS: usize = 512;
const ORBIT_LINE_MAX_SAGITTA_PX: f64 = 0.5;

pub(in crate::presentation::scene) fn orbit_path_points(
    orbit: OrbitElements,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
    blend: f32,
    segment_count: usize,
) -> impl Iterator<Item = Vec3> {
    (0..=segment_count).map(move |step| {
        let mean_anomaly = orbit.mean_anomaly_at_epoch_rad
            + std::f64::consts::TAU * step as f64 / segment_count as f64;
        let position = orbit
            .position_at_mean_anomaly(mean_anomaly)
            .unwrap_or(OrbitalPosition::ZERO);
        display_scale.map_orbital_offset_blended(
            position,
            body_kind,
            parent_display_radius,
            body_display_radius,
            blend,
        )
    })
}

pub(in crate::presentation::scene) fn projected_orbit_radius_px(
    orbit_radius: f32,
    orbit_center: Vec3,
    camera_position: Vec3,
    viewport_height: f32,
    vertical_fov_rad: f32,
) -> f32 {
    if !orbit_radius.is_finite()
        || orbit_radius <= 0.0
        || !viewport_height.is_finite()
        || viewport_height <= 0.0
        || !vertical_fov_rad.is_finite()
        || vertical_fov_rad <= 0.0
        || vertical_fov_rad >= std::f32::consts::PI
    {
        return 0.0;
    }

    let camera_distance = orbit_center.distance(camera_position);
    if !camera_distance.is_finite() || camera_distance <= orbit_radius {
        return viewport_height * 4.0;
    }

    // Treat the orbit's apoapsis bound as a sphere to conservatively estimate
    // its on-screen radius. The pixel focal length converts its angular extent
    // into the same screen-space error used to refine the sphere meshes.
    let radius_ratio = (orbit_radius / camera_distance).clamp(0.0, 0.9999);
    let tangent = radius_ratio / (1.0 - radius_ratio * radius_ratio).sqrt();
    let focal_length_px = viewport_height / (2.0 * (vertical_fov_rad * 0.5).tan());
    (tangent * focal_length_px).min(viewport_height * 4.0)
}

pub(in crate::presentation::scene) fn orbit_line_segment_count(
    projected_radius_px: f32,
    eccentricity: f64,
) -> usize {
    if !projected_radius_px.is_finite() || projected_radius_px <= 0.0 {
        return ORBIT_LINE_MIN_SEGMENTS;
    }

    // For a circular arc, R * (1 - cos(pi / N)) bounds chord sagitta. Add a
    // curvature factor for eccentric ellipses, whose periapsis bends more sharply.
    let screen_radius = f64::from(projected_radius_px.max(1.0));
    let cosine_limit = (1.0 - ORBIT_LINE_MAX_SAGITTA_PX / screen_radius).clamp(-1.0, 1.0);
    let half_segment_angle = cosine_limit.acos();
    let circular_segments = if half_segment_angle > 0.0 {
        (std::f64::consts::PI / half_segment_angle).ceil()
    } else {
        ORBIT_LINE_MAX_SEGMENTS as f64
    };
    let eccentricity = eccentricity.clamp(0.0, 0.999);
    let periapsis_curvature_factor = ((1.0 + eccentricity) / (1.0 - eccentricity).powi(2)).sqrt();
    (circular_segments * periapsis_curvature_factor)
        .ceil()
        .clamp(
            ORBIT_LINE_MIN_SEGMENTS as f64,
            ORBIT_LINE_MAX_SEGMENTS as f64,
        ) as usize
}

pub(in crate::presentation::scene) fn orbit_color(kind: BodyKind) -> Color {
    match kind {
        BodyKind::RockyPlanet => Color::srgba(0.35, 0.63, 0.95, 0.7),
        BodyKind::GasGiant => Color::srgba(0.95, 0.65, 0.38, 0.72),
        BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {
            Color::srgba(0.72, 0.78, 0.88, 0.58)
        }
        BodyKind::Star => Color::WHITE,
    }
}
