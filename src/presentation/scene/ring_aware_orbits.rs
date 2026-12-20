use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{BodyKind, BodyRecord, OrbitalPosition, RingGenerationOutcome};
use bevy::prelude::Vec3;

#[derive(Clone, Copy)]
pub(super) struct MoonOrbitMapping {
    /// Host radius in system-scene display units.
    pub(super) parent_display_radius: f32,
    /// Dimensionless multiplier applied after mapping an orbit offset into display units.
    pub(super) orbit_display_scale: f32,
}

/// Apply a scale measured in display units per physical display unit to a meter-valued offset.
/// The returned offset is in system-scene display units; the conversion divides by meters/display unit.
pub(super) fn scale_orbital_offset(physical_offset: OrbitalPosition, scale: f64) -> Vec3 {
    let display_units_per_meter = scale / DisplayScale::METERS_PER_DISPLAY_UNIT;
    Vec3::new(
        (physical_offset.x_m * display_units_per_meter) as f32,
        (physical_offset.y_m * display_units_per_meter) as f32,
        (physical_offset.z_m * display_units_per_meter) as f32,
    )
}

/// Return the parent radius and constant orbit expansion shared by moon positions and paths.
pub(super) fn moon_orbit_mapping(
    display_scale: &DisplayScale,
    moon: &BodyRecord,
    host: &BodyRecord,
    host_presentation_radius: f32,
    host_display_radius: f32,
    moon_display_radius: f32,
    blend: f32,
) -> MoonOrbitMapping {
    let Some(orbit) = moon.orbit else {
        return MoonOrbitMapping {
            parent_display_radius: host_presentation_radius,
            orbit_display_scale: 1.0,
        };
    };
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return MoonOrbitMapping {
            parent_display_radius: host_presentation_radius,
            orbit_display_scale: 1.0,
        };
    };
    if !host.radius_m.is_finite() || host.radius_m <= 0.0 {
        return MoonOrbitMapping {
            parent_display_radius: host_presentation_radius,
            orbit_display_scale: 1.0,
        };
    }

    let ring_outer_display_radius =
        (profile.outer_radius_m / host.radius_m * f64::from(host_display_radius)) as f32;
    // Dimensionless multiplier on the mapped system-scene orbit offset.
    let orbit_scale = display_scale.ring_clearance_orbit_scale(
        orbit,
        moon.kind,
        host_display_radius,
        moon_display_radius,
        ring_outer_display_radius,
        blend,
    );
    MoonOrbitMapping {
        parent_display_radius: host_display_radius,
        orbit_display_scale: orbit_scale,
    }
}

/// Map ring-host minor moons with the same host-relative scale used by the visible ring radii.
/// The rendered host radius already blends from its adaptive radius to its physical radius, so
/// scaling the moon orbit by that same radius keeps gaps and bands registered throughout zoom.
pub(super) fn map_moon_orbit_offset(
    display_scale: &DisplayScale,
    physical_offset: OrbitalPosition,
    moon: &BodyRecord,
    host: &BodyRecord,
    moon_display_radius: f32,
    blend: f32,
    mapping: MoonOrbitMapping,
) -> Vec3 {
    let has_generated_ring = matches!(
        host.ring_generation.as_ref(),
        Some(RingGenerationOutcome::Generated { .. })
    );
    if display_scale.mode() == ScaleMode::Adaptive
        && moon.kind == BodyKind::MinorMoon
        && has_generated_ring
        && host.radius_m.is_finite()
        && host.radius_m > 0.0
        && mapping.parent_display_radius.is_finite()
        && mapping.parent_display_radius > 0.0
    {
        // Host-local mapping from physical meters to system-scene display units (display units/meter).
        let host_display_per_meter = f64::from(mapping.parent_display_radius) / host.radius_m;
        return Vec3::new(
            (physical_offset.x_m * host_display_per_meter) as f32,
            (physical_offset.y_m * host_display_per_meter) as f32,
            (physical_offset.z_m * host_display_per_meter) as f32,
        );
    }

    display_scale.map_orbital_offset_blended(
        physical_offset,
        moon.kind,
        mapping.parent_display_radius,
        moon_display_radius,
        blend,
    ) * mapping.orbit_display_scale
}
