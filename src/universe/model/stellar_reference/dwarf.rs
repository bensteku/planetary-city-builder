use super::super::{LuminosityClass, SpectralClass, SpectralType};
use super::interpolate;

#[derive(Clone, Copy)]
struct DwarfAnchor {
    spectral_class: SpectralClass,
    subtype: u8,
    temperature_k: f64,
    mass_solar: f64,
    radius_solar: f64,
}

// Rounded subtype means from Mamajek et al., dwarf sequence version 2021.03.02.
// Order is hot to cool. Mass and radius are solar units; temperature is kelvin.
const DWARF_SEQUENCE: [DwarfAnchor; 50] = [
    dwarf(SpectralClass::A, 0, 9_700.0, 2.18, 2.193),
    dwarf(SpectralClass::A, 1, 9_300.0, 2.05, 2.136),
    dwarf(SpectralClass::A, 2, 8_800.0, 1.98, 2.117),
    dwarf(SpectralClass::A, 3, 8_600.0, 1.86, 1.861),
    dwarf(SpectralClass::A, 4, 8_250.0, 1.93, 1.794),
    dwarf(SpectralClass::A, 5, 8_100.0, 1.88, 1.785),
    dwarf(SpectralClass::A, 6, 7_910.0, 1.83, 1.775),
    dwarf(SpectralClass::A, 7, 7_760.0, 1.77, 1.750),
    dwarf(SpectralClass::A, 8, 7_590.0, 1.81, 1.747),
    dwarf(SpectralClass::A, 9, 7_400.0, 1.75, 1.747),
    dwarf(SpectralClass::F, 0, 7_220.0, 1.61, 1.728),
    dwarf(SpectralClass::F, 1, 7_020.0, 1.50, 1.679),
    dwarf(SpectralClass::F, 2, 6_820.0, 1.46, 1.622),
    dwarf(SpectralClass::F, 3, 6_750.0, 1.44, 1.578),
    dwarf(SpectralClass::F, 4, 6_670.0, 1.38, 1.533),
    dwarf(SpectralClass::F, 5, 6_550.0, 1.33, 1.473),
    dwarf(SpectralClass::F, 6, 6_350.0, 1.25, 1.359),
    dwarf(SpectralClass::F, 7, 6_280.0, 1.21, 1.324),
    dwarf(SpectralClass::F, 8, 6_180.0, 1.18, 1.221),
    dwarf(SpectralClass::F, 9, 6_050.0, 1.13, 1.167),
    dwarf(SpectralClass::G, 0, 5_930.0, 1.06, 1.100),
    dwarf(SpectralClass::G, 1, 5_860.0, 1.03, 1.060),
    dwarf(SpectralClass::G, 2, 5_770.0, 1.00, 1.012),
    dwarf(SpectralClass::G, 3, 5_720.0, 0.99, 1.002),
    dwarf(SpectralClass::G, 4, 5_680.0, 0.985, 0.991),
    dwarf(SpectralClass::G, 5, 5_660.0, 0.98, 0.977),
    dwarf(SpectralClass::G, 6, 5_600.0, 0.97, 0.949),
    dwarf(SpectralClass::G, 7, 5_550.0, 0.95, 0.927),
    dwarf(SpectralClass::G, 8, 5_480.0, 0.94, 0.914),
    dwarf(SpectralClass::G, 9, 5_380.0, 0.90, 0.853),
    dwarf(SpectralClass::K, 0, 5_270.0, 0.88, 0.813),
    dwarf(SpectralClass::K, 1, 5_170.0, 0.86, 0.797),
    dwarf(SpectralClass::K, 2, 5_100.0, 0.82, 0.783),
    dwarf(SpectralClass::K, 3, 4_830.0, 0.78, 0.755),
    dwarf(SpectralClass::K, 4, 4_600.0, 0.73, 0.713),
    dwarf(SpectralClass::K, 5, 4_440.0, 0.70, 0.701),
    dwarf(SpectralClass::K, 6, 4_300.0, 0.69, 0.669),
    dwarf(SpectralClass::K, 7, 4_100.0, 0.64, 0.630),
    dwarf(SpectralClass::K, 8, 3_990.0, 0.62, 0.615),
    dwarf(SpectralClass::K, 9, 3_930.0, 0.59, 0.608),
    dwarf(SpectralClass::M, 0, 3_850.0, 0.57, 0.588),
    dwarf(SpectralClass::M, 1, 3_660.0, 0.50, 0.501),
    dwarf(SpectralClass::M, 2, 3_560.0, 0.44, 0.446),
    dwarf(SpectralClass::M, 3, 3_430.0, 0.37, 0.361),
    dwarf(SpectralClass::M, 4, 3_210.0, 0.23, 0.274),
    dwarf(SpectralClass::M, 5, 3_060.0, 0.162, 0.196),
    dwarf(SpectralClass::M, 6, 2_810.0, 0.102, 0.137),
    dwarf(SpectralClass::M, 7, 2_680.0, 0.090, 0.120),
    dwarf(SpectralClass::M, 8, 2_570.0, 0.085, 0.114),
    dwarf(SpectralClass::M, 9, 2_380.0, 0.079, 0.102),
];

pub(super) fn dwarf_temperature_k(spectral_type: SpectralType) -> Option<f64> {
    DWARF_SEQUENCE
        .iter()
        .find(|anchor| {
            anchor.spectral_class == spectral_type.class
                && anchor.subtype == spectral_type.subtype.value()
        })
        .map(|anchor| anchor.temperature_k)
}

pub fn dwarf_mass_radius_at_temperature(temperature_k: f64) -> Option<(f64, f64)> {
    if temperature_k > DWARF_SEQUENCE[0].temperature_k {
        return hot_dwarf_mass_radius(temperature_k);
    }
    temperature_pair(temperature_k)
}

pub fn dwarf_reference_mass_solar(spectral_type: SpectralType) -> Option<f64> {
    DWARF_SEQUENCE
        .iter()
        .find(|anchor| {
            anchor.spectral_class == spectral_type.class
                && anchor.subtype == spectral_type.subtype.value()
        })
        .map(|anchor| anchor.mass_solar)
        .or_else(|| {
            matches!(spectral_type.class, SpectralClass::O | SpectralClass::B)
                .then(|| {
                    super::class_temperature::class_temperature_k(
                        spectral_type,
                        LuminosityClass::MainSequence,
                    )
                })
                .flatten()
                .map(hot_dwarf_mass_solar)
        })
}

fn hot_dwarf_mass_radius(temperature_k: f64) -> Option<(f64, f64)> {
    if !(10_000.0..=60_000.0).contains(&temperature_k) {
        return None;
    }
    let mass_solar = hot_dwarf_mass_solar(temperature_k);
    let radius_solar = 2.193 * (mass_solar / 2.18).powf(0.55);
    Some((mass_solar, radius_solar))
}

fn hot_dwarf_mass_solar(temperature_k: f64) -> f64 {
    if temperature_k >= 28_000.0 {
        17.8 * (temperature_k / 30_000.0).powf(3.0)
    } else {
        2.18 * (temperature_k / 9_700.0).powf(1.85)
    }
}

fn temperature_pair(temperature_k: f64) -> Option<(f64, f64)> {
    if !temperature_k.is_finite() {
        return None;
    }
    let pair_index = DWARF_SEQUENCE
        .windows(2)
        .position(|pair| {
            temperature_k <= pair[0].temperature_k && temperature_k >= pair[1].temperature_k
        })
        .unwrap_or_else(|| {
            if temperature_k > DWARF_SEQUENCE[0].temperature_k {
                0
            } else {
                DWARF_SEQUENCE.len() - 2
            }
        });
    let hot = &DWARF_SEQUENCE[pair_index];
    let cool = &DWARF_SEQUENCE[pair_index + 1];
    let fraction = ((hot.temperature_k - temperature_k) / (hot.temperature_k - cool.temperature_k))
        .clamp(0.0, 1.0);
    Some((
        interpolate(hot.mass_solar, cool.mass_solar, fraction),
        interpolate(hot.radius_solar, cool.radius_solar, fraction),
    ))
}

const fn dwarf(
    spectral_class: SpectralClass,
    subtype: u8,
    temperature_k: f64,
    mass_solar: f64,
    radius_solar: f64,
) -> DwarfAnchor {
    DwarfAnchor {
        spectral_class,
        subtype,
        temperature_k,
        mass_solar,
        radius_solar,
    }
}
