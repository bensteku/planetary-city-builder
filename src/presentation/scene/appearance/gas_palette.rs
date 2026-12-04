use super::seed::AppearanceRandom;

pub(in crate::presentation::scene::appearance) fn interpolate_color(
    first: [f32; 3],
    second: [f32; 3],
    amount: f32,
) -> [f32; 3] {
    std::array::from_fn(|index| first[index] + (second[index] - first[index]) * amount)
}

pub(in crate::presentation::scene::appearance) fn gas_color_ramp(
    cold: [f32; 3],
    saturn_like: [f32; 3],
    jovian_like: [f32; 3],
    irradiation_factor: f32,
) -> [f32; 3] {
    if irradiation_factor < 0.35 {
        interpolate_color(cold, saturn_like, irradiation_factor / 0.35)
    } else {
        interpolate_color(saturn_like, jovian_like, (irradiation_factor - 0.35) / 0.65)
    }
}

pub(in crate::presentation::scene::appearance) fn srgb_to_hsv(color: [f32; 3]) -> [f32; 3] {
    let maximum = color[0].max(color[1]).max(color[2]);
    let minimum = color[0].min(color[1]).min(color[2]);
    let chroma = maximum - minimum;
    let hue = if chroma <= f32::EPSILON {
        0.0
    } else if maximum == color[0] {
        ((color[1] - color[2]) / chroma).rem_euclid(6.0) / 6.0
    } else if maximum == color[1] {
        ((color[2] - color[0]) / chroma + 2.0) / 6.0
    } else {
        ((color[0] - color[1]) / chroma + 4.0) / 6.0
    };
    let saturation = if maximum <= f32::EPSILON {
        0.0
    } else {
        chroma / maximum
    };
    [hue.rem_euclid(1.0), saturation, maximum]
}

pub(in crate::presentation::scene::appearance) fn hsv_to_srgb(
    hue: f32,
    saturation: f32,
    value: f32,
) -> [f32; 3] {
    let hue_sector = hue.rem_euclid(1.0) * 6.0;
    let chroma = value * saturation;
    let secondary = chroma * (1.0 - (hue_sector.rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = if hue_sector < 1.0 {
        (chroma, secondary, 0.0)
    } else if hue_sector < 2.0 {
        (secondary, chroma, 0.0)
    } else if hue_sector < 3.0 {
        (0.0, chroma, secondary)
    } else if hue_sector < 4.0 {
        (0.0, secondary, chroma)
    } else if hue_sector < 5.0 {
        (secondary, 0.0, chroma)
    } else {
        (chroma, 0.0, secondary)
    };
    let offset = value - chroma;
    [red + offset, green + offset, blue + offset]
}

pub(in crate::presentation::scene::appearance) fn vary_gas_palette_color(
    color: [f32; 3],
    hue_offset: f32,
    saturation_scale: f32,
    value_scale: f32,
) -> [f32; 3] {
    let [hue, saturation, value] = srgb_to_hsv(color);
    hsv_to_srgb(
        hue + hue_offset,
        (saturation * saturation_scale).clamp(0.0, 1.0),
        (value * value_scale).clamp(0.0, 1.0),
    )
}

pub(in crate::presentation::scene::appearance) fn derive_gas_storm_color(
    base_color: [f32; 3],
    band_color: [f32; 3],
    whimsy: f32,
) -> [f32; 3] {
    let family_color = interpolate_color(base_color, band_color, 0.5);
    let [family_hue, family_saturation, family_value] = srgb_to_hsv(family_color);

    if family_saturation < 0.14 {
        let saturation = whimsy * 0.28;
        return hsv_to_srgb(family_hue + whimsy * 0.18, saturation, family_value * 0.54);
    }

    let warm_family = family_hue <= 0.16 || family_hue >= 0.94;
    let cool_family = (0.48..=0.76).contains(&family_hue);
    let target_hue = if warm_family {
        0.025
    } else if cool_family {
        family_hue + if family_hue < 0.62 { 0.025 } else { -0.012 }
    } else {
        family_hue
    };
    let hue_delta = (target_hue - family_hue + 0.5).rem_euclid(1.0) - 0.5;
    let family_pull = if warm_family { 0.56 } else { 0.28 };
    let blue_green_shift = if cool_family && family_hue < 0.62 {
        0.025
    } else {
        0.0
    };
    let hue = family_hue + hue_delta * family_pull + blue_green_shift;
    let saturation = (family_saturation * 1.08 + 0.06).clamp(0.18, 0.94);
    let value_scale = if cool_family {
        0.74
    } else if warm_family {
        0.72
    } else {
        0.66
    };
    hsv_to_srgb(
        hue,
        saturation,
        (family_value * value_scale).clamp(0.0, 1.0),
    )
}

pub(in crate::presentation::scene::appearance) fn reinforce_cool_major_storm(
    storm_color: [f32; 3],
    base_color: [f32; 3],
    band_color: [f32; 3],
    major_storm: bool,
) -> [f32; 3] {
    if !major_storm {
        return storm_color;
    }

    let family_color = interpolate_color(base_color, band_color, 0.5);
    let [family_hue, family_saturation, _] = srgb_to_hsv(family_color);
    if family_saturation < 0.14 || !(0.48..=0.76).contains(&family_hue) {
        return storm_color;
    }

    let [storm_hue, storm_saturation, storm_value] = srgb_to_hsv(storm_color);
    hsv_to_srgb(storm_hue, storm_saturation, storm_value.max(0.58))
}

pub(in crate::presentation::scene::appearance) fn gas_white_cloud_bias(
    base_color: [f32; 3],
    band_color: [f32; 3],
) -> f32 {
    let family_color = interpolate_color(base_color, band_color, 0.5);
    let [family_hue, family_saturation, _] = srgb_to_hsv(family_color);
    if family_saturation < 0.14 {
        0.34
    } else if (0.48..=0.76).contains(&family_hue) {
        0.28
    } else {
        0.0
    }
}

pub(in crate::presentation::scene::appearance) fn whimsical_gas_palette(
    random: &mut AppearanceRandom,
) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let base_hue = random.range_f32(0.0, 1.0);
    let band_hue = base_hue + random.range_f32(-0.24, 0.24);
    let storm_hue = base_hue + random.range_f32(-0.5, 0.5);
    (
        hsv_to_srgb(
            base_hue,
            random.range_f32(0.28, 0.94),
            random.range_f32(0.42, 0.90),
        ),
        hsv_to_srgb(
            band_hue,
            random.range_f32(0.32, 1.0),
            random.range_f32(0.48, 1.0),
        ),
        hsv_to_srgb(
            storm_hue,
            random.range_f32(0.38, 1.0),
            random.range_f32(0.56, 1.0),
        ),
    )
}

#[cfg(test)]
#[path = "gas_palette/tests.rs"]
mod tests;
