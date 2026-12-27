use super::super::{SpectralClass, SpectralType};
use super::interpolate;

#[derive(Clone, Copy)]
struct GiantTemperatureAnchor {
    spectral_class: SpectralClass,
    subtype: u8,
    temperature_k: f64,
}

// Mean effective temperatures from Dyck et al. (1996), Table 5. K6-K9 and M0
// are linearly interpolated between K5 and M1 because the table has no rows for them.
const GIANT_TEMPERATURE_SEQUENCE: [GiantTemperatureAnchor; 14] = [
    giant_temperature(SpectralClass::K, 1, 4_510.0),
    giant_temperature(SpectralClass::K, 2, 4_370.0),
    giant_temperature(SpectralClass::K, 3, 4_230.0),
    giant_temperature(SpectralClass::K, 4, 4_090.0),
    giant_temperature(SpectralClass::K, 5, 3_920.0),
    giant_temperature(SpectralClass::K, 6, 3_906.0),
    giant_temperature(SpectralClass::K, 7, 3_892.0),
    giant_temperature(SpectralClass::K, 8, 3_878.0),
    giant_temperature(SpectralClass::K, 9, 3_863.0),
    giant_temperature(SpectralClass::M, 0, 3_849.0),
    giant_temperature(SpectralClass::M, 1, 3_835.0),
    giant_temperature(SpectralClass::M, 2, 3_740.0),
    giant_temperature(SpectralClass::M, 3, 3_675.0),
    giant_temperature(SpectralClass::M, 4, 3_595.0),
];

#[derive(Clone, Copy)]
struct GiantRadiusAnchor {
    sequence_index: usize,
    mean_radius_solar: f64,
    uncertainty_solar: f64,
}

// Dyck et al. (1996), Table 6, radius means and quoted 1-sigma uncertainties.
const GIANT_RADIUS_ANCHORS: [GiantRadiusAnchor; 4] = [
    giant_radius(0, 16.0, 2.0),   // K1 III
    giant_radius(3, 31.0, 6.0),   // K4 III
    giant_radius(9, 40.0, 2.0),   // M0 III
    giant_radius(13, 83.0, 19.0), // M4 III
];

pub(super) fn giant_temperature_k(spectral_type: SpectralType) -> Option<f64> {
    GIANT_TEMPERATURE_SEQUENCE
        .iter()
        .find(|anchor| {
            anchor.spectral_class == spectral_type.class
                && anchor.subtype == spectral_type.subtype.value()
        })
        .map(|anchor| anchor.temperature_k)
}

pub fn giant_temperature_bounds(spectral_type: SpectralType) -> Option<(f64, f64)> {
    let index = giant_temperature_index(spectral_type)?;
    temperature_bounds(index)
}

pub fn giant_radius_support(spectral_type: SpectralType) -> Option<(f64, f64)> {
    let (mean, uncertainty) = giant_radius_reference(spectral_type)?;
    Some((mean - uncertainty, mean + uncertainty))
}

pub fn giant_radius_reference(spectral_type: SpectralType) -> Option<(f64, f64)> {
    let sequence_index = giant_temperature_index(spectral_type)?;
    if sequence_index > 13 {
        return None;
    }
    let pair = GIANT_RADIUS_ANCHORS.windows(2).find(|pair| {
        sequence_index >= pair[0].sequence_index && sequence_index <= pair[1].sequence_index
    })?;
    let fraction = (sequence_index - pair[0].sequence_index) as f64
        / (pair[1].sequence_index - pair[0].sequence_index) as f64;
    let mean = interpolate(
        pair[0].mean_radius_solar,
        pair[1].mean_radius_solar,
        fraction,
    );
    let uncertainty = interpolate(
        pair[0].uncertainty_solar,
        pair[1].uncertainty_solar,
        fraction,
    );
    Some((mean, uncertainty))
}

fn giant_temperature_index(spectral_type: SpectralType) -> Option<usize> {
    GIANT_TEMPERATURE_SEQUENCE.iter().position(|anchor| {
        anchor.spectral_class == spectral_type.class
            && anchor.subtype == spectral_type.subtype.value()
    })
}

fn temperature_bounds(index: usize) -> Option<(f64, f64)> {
    let anchor = GIANT_TEMPERATURE_SEQUENCE.get(index)?;
    let center = anchor.temperature_k;
    let hot_spacing = if index > 0 {
        GIANT_TEMPERATURE_SEQUENCE[index - 1].temperature_k - center
    } else {
        center - GIANT_TEMPERATURE_SEQUENCE.get(index + 1)?.temperature_k
    };
    let cool_spacing = if index + 1 < GIANT_TEMPERATURE_SEQUENCE.len() {
        center - GIANT_TEMPERATURE_SEQUENCE[index + 1].temperature_k
    } else {
        GIANT_TEMPERATURE_SEQUENCE[index - 1].temperature_k - center
    };
    Some((center - cool_spacing * 0.5, center + hot_spacing * 0.5))
}

const fn giant_temperature(
    spectral_class: SpectralClass,
    subtype: u8,
    temperature_k: f64,
) -> GiantTemperatureAnchor {
    GiantTemperatureAnchor {
        spectral_class,
        subtype,
        temperature_k,
    }
}

const fn giant_radius(
    sequence_index: usize,
    mean_radius_solar: f64,
    uncertainty_solar: f64,
) -> GiantRadiusAnchor {
    GiantRadiusAnchor {
        sequence_index,
        mean_radius_solar,
        uncertainty_solar,
    }
}
