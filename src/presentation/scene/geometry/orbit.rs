use crate::universe::BodyKind;
use bevy::prelude::Color;

pub(in crate::presentation::scene) fn orbit_color(kind: BodyKind) -> Color {
    match kind {
        BodyKind::RockyPlanet => Color::srgba(0.35, 0.63, 0.95, 0.7),
        BodyKind::GasGiant => Color::srgba(0.95, 0.65, 0.38, 0.72),
        BodyKind::RockyMoon | BodyKind::IcyMoon | BodyKind::MinorMoon => {
            Color::srgba(0.72, 0.78, 0.88, 0.58)
        }
        BodyKind::Star | BodyKind::WhiteDwarf | BodyKind::NeutronStar => Color::WHITE,
        BodyKind::BrownDwarf => Color::srgb(0.82, 0.47, 0.29),
        BodyKind::BlackHole => Color::srgb(0.75, 0.55, 0.92),
    }
}
