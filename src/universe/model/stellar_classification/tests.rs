use super::super::constants::{SOLAR_LUMINOSITY_W, SOLAR_MASS_KG, SOLAR_RADIUS_M};
use super::{
    LuminosityClass, SpectralClass, SpectralSubtype, SpectralType, StellarClassification,
    StellarClassificationError, approximate_stellar_classification,
};

fn classification(mass_solar: f64, radius_solar: f64, luminosity_solar: f64) -> String {
    approximate_stellar_classification(
        mass_solar * SOLAR_MASS_KG,
        radius_solar * SOLAR_RADIUS_M,
        luminosity_solar * SOLAR_LUMINOSITY_W,
    )
    .expect("fixture should have an ordinary-star classification")
    .to_string()
}

#[test]
fn classifies_reference_stars_from_physical_properties() {
    let fixtures = [
        (0.57, 0.588, 0.0685, "M0 V"),
        (1.00, 1.00, 1.00, "G2 V"),
        (1.98, 1.70, 15.6, "A2 V"),
        (1.00, 2.00, 5.00, "F9 IV"),
        (1.00, 10.0, 28.8, "K3 III"),
    ];

    for (mass, radius, luminosity, expected) in fixtures {
        assert_eq!(classification(mass, radius, luminosity), expected);
    }
}

#[test]
fn subtype_bounds_are_checked_by_construction_and_deserialization() {
    assert_eq!(SpectralSubtype::new(0).unwrap().value(), 0);
    assert_eq!(SpectralSubtype::new(9).unwrap().value(), 9);
    assert_eq!(
        SpectralSubtype::new(10),
        Err(StellarClassificationError::InvalidSpectralSubtype(10))
    );
    assert!(serde_json::from_str::<SpectralSubtype>("10").is_err());
}

#[test]
fn unsupported_generation_combinations_are_rejected() {
    let subtype = SpectralSubtype::new(2).unwrap();
    let supported = StellarClassification::new(
        SpectralType::new(SpectralClass::G, subtype),
        LuminosityClass::MainSequence,
    );
    assert!(supported.validate_for_generation().is_ok());

    let unsupported = StellarClassification::new(
        SpectralType::new(SpectralClass::O, subtype),
        LuminosityClass::MainSequence,
    );
    assert!(matches!(
        unsupported.validate_for_generation(),
        Err(StellarClassificationError::UnsupportedGenerationCombination { .. })
    ));
}
