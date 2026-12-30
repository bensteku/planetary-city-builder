use bevy::math::DVec3;

use crate::{
    starfield::{StarfieldOffsetM, StarfieldPositionM, StarfieldRotation},
    universe::SystemLocalization,
};

#[cfg(test)]
mod tests;

const METERS_PER_PARSEC: f64 = 3.085_677_581_491_367e16;

/// Input distance in meters corresponding to the one-parsec reference point.
pub(in crate::presentation) const DISTANCE_COMPRESSION_REFERENCE_DISTANCE_M: f64 =
    METERS_PER_PARSEC;
/// Base mapping output in display units for one parsec of physical input distance.
const BASE_DISPLAY_UNITS_AT_REFERENCE_DISTANCE: f64 = 10.0;
/// Dimensionless presentation multiplier on mapped interstellar display distances.
pub(in crate::presentation) const INTERSTELLAR_DISTANCE_PRESENTATION_SCALE: f64 = 3.0;
/// Output distance in display units for one parsec of physical input distance.
pub(in crate::presentation) const INTERSTELLAR_DISPLAY_UNITS_AT_REFERENCE_DISTANCE: f64 =
    BASE_DISPLAY_UNITS_AT_REFERENCE_DISTANCE * INTERSTELLAR_DISTANCE_PRESENTATION_SCALE;
/// Base radial output cap in interstellar display units, before presentation scaling.
const BASE_MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS: f64 = 10_000.0;
/// Maximum mapped radial distance in the interstellar display frame, in display units (`DU`).
pub(in crate::presentation) const MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS: f64 =
    BASE_MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS * INTERSTELLAR_DISTANCE_PRESENTATION_SCALE;

/// Marker-envelope radius in interstellar display units (`DU`). Component fractions from the
/// center-composition data multiply this world-space radius; camera projection determines pixels.
pub(in crate::presentation) const SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS: f64 = 0.57;

/// An interstellar presentation position, in display units (`DU`) from the starfield origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct InterstellarDisplayPosition {
    value_du: DVec3,
}

impl InterstellarDisplayPosition {
    pub(super) const STARFIELD_ORIGIN: Self = Self {
        value_du: DVec3::ZERO,
    };

    pub(super) fn from_display_units(value_du: DVec3) -> Option<Self> {
        value_du.is_finite().then_some(Self { value_du })
    }

    /// Subtract a camera/view origin in display units before converting to renderer `f32`s.
    pub(super) fn relative_to(self, view_origin: Self) -> Option<DVec3> {
        let relative = self.value_du - view_origin.value_du;
        relative.is_finite().then_some(relative)
    }
}

/// Derived marker transform data. Global physical localization remains owned by the universe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct InterstellarMarkerPlacement {
    pub(super) position: InterstellarDisplayPosition,
    pub(super) system_to_starfield_rotation: StarfieldRotation,
}

/// Compress a system's starfield-origin position into the bounded interstellar display frame.
pub(super) fn map_system_localization(
    localization: SystemLocalization,
) -> Option<InterstellarMarkerPlacement> {
    localization.validate().ok()?;

    // Keep subtraction in the physical f64 domain; only the compressed result is display data.
    let offset_from_starfield_origin = localization
        .position_m()
        .offset_from(StarfieldPositionM::ORIGIN);
    let position = map_starfield_offset(offset_from_starfield_origin)?;

    Some(InterstellarMarkerPlacement {
        position,
        system_to_starfield_rotation: localization.system_to_starfield_rotation(),
    })
}

/// Convert a dimensionless Step 3 component-radius fraction to display units (`DU`).
pub(super) fn marker_radius_display_units(radius_fraction: f32) -> Option<f64> {
    if !radius_fraction.is_finite() || !(0.0..=1.0).contains(&radius_fraction) {
        return None;
    }

    Some(SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS * f64::from(radius_fraction))
}

fn map_starfield_offset(offset_m: StarfieldOffsetM) -> Option<InterstellarDisplayPosition> {
    let distance_m = offset_m.length_m()?;
    if distance_m == 0.0 {
        return Some(InterstellarDisplayPosition::STARFIELD_ORIGIN);
    }

    let radius_du = (INTERSTELLAR_DISPLAY_UNITS_AT_REFERENCE_DISTANCE
        * (distance_m / DISTANCE_COMPRESSION_REFERENCE_DISTANCE_M).ln_1p()
        / std::f64::consts::LN_2)
        .min(MAX_INTERSTELLAR_RADIUS_DISPLAY_UNITS);
    let radial_scale_du_per_m = radius_du / distance_m;
    let position_du = DVec3::new(offset_m.x_m, offset_m.y_m, offset_m.z_m) * radial_scale_du_per_m;

    position_du
        .is_finite()
        .then_some(InterstellarDisplayPosition {
            value_du: position_du,
        })
}
