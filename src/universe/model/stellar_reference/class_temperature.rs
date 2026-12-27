use super::super::{LuminosityClass, SpectralClass, SpectralSubtype, SpectralType};
use super::{dwarf::dwarf_temperature_k, giant::giant_temperature_k, interpolate};

#[derive(Clone, Copy)]
struct BroadTemperatureRange {
    spectral_class: SpectralClass,
    dwarf_hot_k: f64,
    dwarf_cool_k: f64,
    giant_hot_k: f64,
    giant_cool_k: f64,
    supergiant_hot_k: f64,
    supergiant_cool_k: f64,
}

// Representative class V/III/I endpoints, in kelvin. The sparse published anchors are
// interpolated over decimal subtypes; class IV and II interpolate between neighboring classes.
const BROAD_TEMPERATURE_RANGES: [BroadTemperatureRange; 7] = [
    broad_temperature_range(
        SpectralClass::O,
        50_000.0,
        30_500.0,
        50_000.0,
        32_000.0,
        47_300.0,
        32_600.0,
    ),
    broad_temperature_range(
        SpectralClass::B,
        30_000.0,
        10_500.0,
        29_000.0,
        11_900.0,
        26_500.0,
        10_500.0,
    ),
    broad_temperature_range(
        SpectralClass::A,
        9_700.0,
        7_400.0,
        9_900.0,
        7_400.0,
        9_730.0,
        7_400.0,
    ),
    broad_temperature_range(
        SpectralClass::F,
        7_220.0,
        6_050.0,
        7_150.0,
        6_050.0,
        7_700.0,
        6_050.0,
    ),
    broad_temperature_range(
        SpectralClass::G,
        5_930.0,
        5_380.0,
        5_850.0,
        5_000.0,
        5_550.0,
        4_500.0,
    ),
    broad_temperature_range(
        SpectralClass::K,
        5_270.0,
        3_930.0,
        4_750.0,
        3_800.0,
        4_420.0,
        3_500.0,
    ),
    broad_temperature_range(
        SpectralClass::M,
        3_850.0,
        2_380.0,
        3_800.0,
        3_000.0,
        3_650.0,
        2_500.0,
    ),
];

pub fn class_temperature_bounds(
    spectral_type: SpectralType,
    luminosity_class: LuminosityClass,
) -> Option<(f64, f64)> {
    let center = class_temperature_k(spectral_type, luminosity_class)?;
    let subtype = spectral_type.subtype.value();
    let hot_spacing = if subtype > 0 {
        class_temperature_k(
            SpectralType::new(spectral_type.class, SpectralSubtype::new(subtype - 1).ok()?),
            luminosity_class,
        )? - center
    } else {
        center
            - class_temperature_k(
                SpectralType::new(spectral_type.class, SpectralSubtype::new(1).ok()?),
                luminosity_class,
            )?
    };
    let cool_spacing = if subtype < 9 {
        center
            - class_temperature_k(
                SpectralType::new(spectral_type.class, SpectralSubtype::new(subtype + 1).ok()?),
                luminosity_class,
            )?
    } else {
        class_temperature_k(
            SpectralType::new(spectral_type.class, SpectralSubtype::new(8).ok()?),
            luminosity_class,
        )? - center
    };
    let mut lower = center - cool_spacing * 0.5;
    let mut upper = center + hot_spacing * 0.5;
    if subtype == 0
        && let Some(previous_class) = adjacent_spectral_class(spectral_type.class, false)
    {
        let previous = class_temperature_k(
            SpectralType::new(previous_class, SpectralSubtype::new(9).ok()?),
            luminosity_class,
        )?;
        upper = (center + previous) * 0.5;
    }
    if subtype == 9
        && let Some(next_class) = adjacent_spectral_class(spectral_type.class, true)
    {
        let next = class_temperature_k(
            SpectralType::new(next_class, SpectralSubtype::new(0).ok()?),
            luminosity_class,
        )?;
        lower = (center + next) * 0.5;
    }
    Some((lower, upper))
}

pub fn class_type_for_temperature(
    temperature_k: f64,
    luminosity_class: LuminosityClass,
) -> Option<SpectralType> {
    if !temperature_k.is_finite() || !(2_000.0..=60_000.0).contains(&temperature_k) {
        return None;
    }
    let mut best: Option<(f64, SpectralType)> = None;
    for spectral_class in [
        SpectralClass::O,
        SpectralClass::B,
        SpectralClass::A,
        SpectralClass::F,
        SpectralClass::G,
        SpectralClass::K,
        SpectralClass::M,
    ] {
        for subtype in 0..=9 {
            let spectral_type =
                SpectralType::new(spectral_class, SpectralSubtype::new(subtype).ok()?);
            let center = class_temperature_k(spectral_type, luminosity_class)?;
            let difference = (center - temperature_k).abs();
            if best.is_none_or(|(best_difference, _)| difference < best_difference) {
                best = Some((difference, spectral_type));
            }
        }
    }
    best.map(|(_, spectral_type)| spectral_type)
}

pub(super) fn class_temperature_k(
    spectral_type: SpectralType,
    luminosity_class: LuminosityClass,
) -> Option<f64> {
    if luminosity_class == LuminosityClass::MainSequence
        && let Some(temperature_k) = dwarf_temperature_k(spectral_type)
    {
        return Some(temperature_k);
    }
    if luminosity_class == LuminosityClass::Giant
        && let Some(temperature_k) = giant_temperature_k(spectral_type)
    {
        return Some(temperature_k);
    }

    let range = BROAD_TEMPERATURE_RANGES
        .iter()
        .find(|range| range.spectral_class == spectral_type.class)?;
    let fraction = f64::from(spectral_type.subtype.value()) / 9.0;
    let (hot_k, cool_k) = match luminosity_class {
        LuminosityClass::MainSequence => (range.dwarf_hot_k, range.dwarf_cool_k),
        LuminosityClass::Subgiant => (
            interpolate(range.dwarf_hot_k, range.giant_hot_k, 0.5),
            interpolate(range.dwarf_cool_k, range.giant_cool_k, 0.5),
        ),
        LuminosityClass::Giant => (range.giant_hot_k, range.giant_cool_k),
        LuminosityClass::BrightGiant => (
            interpolate(range.giant_hot_k, range.supergiant_hot_k, 0.5),
            interpolate(range.giant_cool_k, range.supergiant_cool_k, 0.5),
        ),
        LuminosityClass::Supergiant => (range.supergiant_hot_k, range.supergiant_cool_k),
    };
    Some(interpolate(hot_k, cool_k, fraction))
}

fn adjacent_spectral_class(class: SpectralClass, cooler: bool) -> Option<SpectralClass> {
    let classes = [
        SpectralClass::O,
        SpectralClass::B,
        SpectralClass::A,
        SpectralClass::F,
        SpectralClass::G,
        SpectralClass::K,
        SpectralClass::M,
    ];
    let index = classes.iter().position(|candidate| *candidate == class)?;
    if cooler {
        classes.get(index + 1).copied()
    } else {
        index.checked_sub(1).map(|previous| classes[previous])
    }
}

const fn broad_temperature_range(
    spectral_class: SpectralClass,
    dwarf_hot_k: f64,
    dwarf_cool_k: f64,
    giant_hot_k: f64,
    giant_cool_k: f64,
    supergiant_hot_k: f64,
    supergiant_cool_k: f64,
) -> BroadTemperatureRange {
    BroadTemperatureRange {
        spectral_class,
        dwarf_hot_k,
        dwarf_cool_k,
        giant_hot_k,
        giant_cool_k,
        supergiant_hot_k,
        supergiant_cool_k,
    }
}
