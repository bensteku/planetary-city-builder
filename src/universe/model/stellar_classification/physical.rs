use super::super::constants::{GRAVITATIONAL_CONSTANT, SOLAR_LUMINOSITY_W};
use super::super::stellar_reference::class_type_for_temperature;
use super::{LuminosityClass, SpectralType, StellarClassification};

const STEFAN_BOLTZMANN_W_M2_K4: f64 = 5.670_374_419e-8;
const MAX_ORDINARY_STELLAR_LOG_G_CGS: f64 = 6.5;

// Fallback bands cover ordinary labels outside the population reference sequences.
/// Derives effective temperature from luminosity (W) and radius (m).
pub fn effective_temperature_k(luminosity_w: f64, radius_m: f64) -> Option<f64> {
    if !luminosity_w.is_finite() || luminosity_w <= 0.0 || !radius_m.is_finite() || radius_m <= 0.0
    {
        return None;
    }
    let log_surface_flux = luminosity_w.ln()
        - (4.0 * std::f64::consts::PI * STEFAN_BOLTZMANN_W_M2_K4).ln()
        - 2.0 * radius_m.ln();
    let temperature_k = (0.25 * log_surface_flux).exp();
    (temperature_k.is_finite() && temperature_k > 0.0).then_some(temperature_k)
}

/// Approximates an ordinary star's MK label from physical properties.
///
/// Reference subtype sequences provide labels for supported dwarfs, subgiants and cool giants;
/// coarse temperature bands cover other ordinary labels. Gravity distinguishes V and IV, while
/// luminosity separates III, II and I among lower-gravity objects. This intentionally avoids
/// treating every large cool giant as a bright giant solely because its surface gravity is low.
/// Labels remain heuristic and do not replace spectral analysis.
pub fn approximate_stellar_classification(
    mass_kg: f64,
    radius_m: f64,
    luminosity_w: f64,
) -> Option<StellarClassification> {
    if !mass_kg.is_finite() || mass_kg <= 0.0 {
        return None;
    }
    let effective_temperature_k = effective_temperature_k(luminosity_w, radius_m)?;
    let log_g_cgs = (GRAVITATIONAL_CONSTANT.ln() + mass_kg.ln() - 2.0 * radius_m.ln()
        + 100.0_f64.ln())
        / 10.0_f64.ln();
    let luminosity_class =
        luminosity_class_for_properties(log_g_cgs, luminosity_w, effective_temperature_k)?;
    let spectral_type = spectral_type_for_temperature(effective_temperature_k, luminosity_class)?;
    Some(StellarClassification::new(spectral_type, luminosity_class))
}

fn spectral_type_for_temperature(
    temperature_k: f64,
    luminosity_class: LuminosityClass,
) -> Option<SpectralType> {
    class_type_for_temperature(temperature_k, luminosity_class)
}

fn luminosity_class_for_properties(
    log_g_cgs: f64,
    luminosity_w: f64,
    temperature_k: f64,
) -> Option<LuminosityClass> {
    if !log_g_cgs.is_finite() || log_g_cgs > MAX_ORDINARY_STELLAR_LOG_G_CGS {
        return None;
    }
    if temperature_k >= 10_050.0 && log_g_cgs >= 3.0 {
        return Some(if log_g_cgs >= 3.9 {
            LuminosityClass::MainSequence
        } else if log_g_cgs >= 3.8 {
            LuminosityClass::Subgiant
        } else if log_g_cgs >= 3.7 {
            LuminosityClass::Giant
        } else if log_g_cgs >= 3.55 {
            LuminosityClass::BrightGiant
        } else {
            LuminosityClass::Supergiant
        });
    }
    if log_g_cgs >= 4.0 {
        return Some(LuminosityClass::MainSequence);
    }
    if log_g_cgs >= 3.0 {
        return Some(LuminosityClass::Subgiant);
    }
    let luminosity_solar = luminosity_w / SOLAR_LUMINOSITY_W;
    if !luminosity_solar.is_finite() || luminosity_solar <= 0.0 {
        return None;
    }
    Some(if luminosity_solar < 2_000.0 {
        LuminosityClass::Giant
    } else if luminosity_solar < 10_000.0 {
        LuminosityClass::BrightGiant
    } else {
        LuminosityClass::Supergiant
    })
}
