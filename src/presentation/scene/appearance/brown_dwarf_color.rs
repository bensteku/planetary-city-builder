// ATMO 2020, solar metallicity and log10(g [cm/s^2]) = 5, transformed from
// model spectra through CIE 1931 to sRGB as tabulated by Cranmer (2021).
const BROWN_DWARF_COLOR_MODEL: &[(f64, [f32; 3])] = &[
    (200.0, [235.0 / 255.0, 60.0 / 255.0, 45.0 / 255.0]),
    (250.0, [236.0 / 255.0, 64.0 / 255.0, 44.0 / 255.0]),
    (300.0, [236.0 / 255.0, 66.0 / 255.0, 44.0 / 255.0]),
    (400.0, [235.0 / 255.0, 62.0 / 255.0, 54.0 / 255.0]),
    (500.0, [143.0 / 255.0, 44.0 / 255.0, 172.0 / 255.0]),
    (600.0, [82.0 / 255.0, 31.0 / 255.0, 165.0 / 255.0]),
    (700.0, [81.0 / 255.0, 35.0 / 255.0, 167.0 / 255.0]),
    (800.0, [81.0 / 255.0, 32.0 / 255.0, 166.0 / 255.0]),
    (1_000.0, [81.0 / 255.0, 32.0 / 255.0, 166.0 / 255.0]),
    (1_200.0, [74.0 / 255.0, 30.0 / 255.0, 163.0 / 255.0]),
    (1_500.0, [75.0 / 255.0, 26.0 / 255.0, 155.0 / 255.0]),
    (1_800.0, [95.0 / 255.0, 38.0 / 255.0, 169.0 / 255.0]),
    (2_000.0, [125.0 / 255.0, 76.0 / 255.0, 183.0 / 255.0]),
    (2_500.0, [126.0 / 255.0, 128.0 / 255.0, 199.0 / 255.0]),
    (3_000.0, [181.0 / 255.0, 198.0 / 255.0, 221.0 / 255.0]),
];

pub(in crate::presentation::scene) fn brown_dwarf_spectrum_color_srgb(
    temperature_k: f64,
) -> [f32; 3] {
    let temperature_k = if temperature_k.is_finite() {
        temperature_k.clamp(
            BROWN_DWARF_COLOR_MODEL[0].0,
            BROWN_DWARF_COLOR_MODEL[BROWN_DWARF_COLOR_MODEL.len() - 1].0,
        )
    } else {
        1_000.0
    };
    let upper_index = BROWN_DWARF_COLOR_MODEL
        .partition_point(|(sample_temperature, _)| *sample_temperature < temperature_k)
        .clamp(1, BROWN_DWARF_COLOR_MODEL.len() - 1);
    let (lower_temperature, lower_color) = BROWN_DWARF_COLOR_MODEL[upper_index - 1];
    let (upper_temperature, upper_color) = BROWN_DWARF_COLOR_MODEL[upper_index];
    let amount = ((temperature_k - lower_temperature) / (upper_temperature - lower_temperature))
        as f32;
    std::array::from_fn(|channel| {
        let lower_linear = srgb_to_linear(lower_color[channel]);
        let upper_linear = srgb_to_linear(upper_color[channel]);
        linear_to_srgb(lower_linear + (upper_linear - lower_linear) * amount)
    })
}

fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(channel: f32) -> f32 {
    if channel <= 0.003_130_8 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}
