mod sampling;
mod types;

pub(crate) use sampling::class_supports_constraints;
pub use sampling::{
    sample_class_conditioned_stellar_properties,
    sample_class_conditioned_stellar_properties_with_constraints,
    validate_class_conditioned_stellar_properties,
};
pub use types::{
    StellarPhysicalConstraints, StellarPhysicalProperties, StellarPopulationError,
    StellarSampleQuantiles,
};

/// Version for the embedded stellar tables and their interpolation rules.
pub const STELLAR_REFERENCE_DATA_VERSION: u32 = 1;

pub(crate) fn dwarf_reference_mass_solar(spectral_type: super::SpectralType) -> Option<f64> {
    super::stellar_reference::dwarf_reference_mass_solar(spectral_type)
}
