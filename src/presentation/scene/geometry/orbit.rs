use crate::presentation::DisplayScale;
use crate::universe::{BodyKind, OrbitElements, OrbitalPosition};
use bevy::math::Vec3;
use bevy::prelude::Color;

pub(in crate::presentation::scene) fn orbit_display_offset(
    orbit: OrbitElements,
    mean_anomaly_rad: f64,
    display_scale: DisplayScale,
    body_kind: BodyKind,
    parent_display_radius: f32,
    body_display_radius: f32,
    blend: f32,
) -> Vec3 {
    let position = orbit
        .position_at_mean_anomaly(mean_anomaly_rad)
        .unwrap_or(OrbitalPosition::ZERO);
    display_scale.map_orbital_offset_blended(
        position,
        body_kind,
        parent_display_radius,
        body_display_radius,
        blend,
    )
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
