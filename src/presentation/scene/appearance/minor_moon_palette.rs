use super::{gas_giant::AppearancePalette, seed::AppearanceRandom};
use crate::universe::MinorMoonMaterial;

pub(super) fn generate_minor_moon_palette(
    material: Option<MinorMoonMaterial>,
    random: &mut AppearanceRandom,
) -> AppearancePalette {
    let (profile, base, accent, craters, noise) = match material {
        Some(MinorMoonMaterial::PorousIce) => (
            "porous-ice",
            [0.50, 0.54, 0.56],
            [0.72, 0.75, 0.76],
            0.68,
            0.40,
        ),
        Some(MinorMoonMaterial::IceRockMixture) => (
            "ice-rock-mixture",
            [0.40, 0.41, 0.40],
            [0.65, 0.64, 0.58],
            0.82,
            0.46,
        ),
        Some(MinorMoonMaterial::CarbonaceousRock) => (
            "carbonaceous-rock",
            [0.22, 0.23, 0.22],
            [0.39, 0.38, 0.34],
            0.88,
            0.40,
        ),
        Some(MinorMoonMaterial::SilicateRock) => (
            "silicate-rock",
            [0.38, 0.33, 0.28],
            [0.63, 0.52, 0.41],
            0.92,
            0.48,
        ),
        Some(MinorMoonMaterial::MetalRichRock) => (
            "metal-rich-rock",
            [0.27, 0.29, 0.30],
            [0.48, 0.44, 0.37],
            0.80,
            0.38,
        ),
        None => (
            "mixed-regolith",
            [0.36, 0.37, 0.37],
            [0.56, 0.55, 0.51],
            0.82,
            0.43,
        ),
    };

    let brightness = random.range_f32(0.94, 1.06);
    let tint = random.range_f32(-0.018, 0.018);
    let accent_brightness = random.range_f32(0.95, 1.05);
    let accent_tint = random.range_f32(-0.015, 0.02);
    AppearancePalette {
        profile,
        base: vary_color(base, brightness, tint),
        accent: vary_color(accent, accent_brightness, accent_tint),
        bands: 0.0,
        craters,
        noise,
    }
}

fn vary_color(color: [f32; 3], brightness: f32, tint: f32) -> [f32; 3] {
    color.map(|channel| (channel * brightness + tint).clamp(0.03, 0.90))
}
