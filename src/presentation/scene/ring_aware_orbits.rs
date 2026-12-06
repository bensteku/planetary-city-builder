use crate::presentation::DisplayScale;
use crate::universe::{BodyRecord, RingGenerationOutcome};

/// Return the parent radius and constant orbit expansion shared by moon positions and paths.
pub(super) fn moon_orbit_mapping(
    display_scale: &DisplayScale,
    moon: &BodyRecord,
    host: &BodyRecord,
    host_presentation_radius: f32,
    host_display_radius: f32,
    moon_display_radius: f32,
    blend: f32,
) -> (f32, f32) {
    let Some(orbit) = moon.orbit else {
        return (host_presentation_radius, 1.0);
    };
    let Some(RingGenerationOutcome::Generated { profile, .. }) = &host.ring_generation else {
        return (host_presentation_radius, 1.0);
    };
    if !host.radius_m.is_finite() || host.radius_m <= 0.0 {
        return (host_presentation_radius, 1.0);
    }

    let ring_outer_display_radius =
        (profile.outer_radius_m / host.radius_m * f64::from(host_display_radius)) as f32;
    let orbit_scale = display_scale.ring_clearance_orbit_scale(
        orbit,
        moon.kind,
        host_display_radius,
        moon_display_radius,
        ring_outer_display_radius,
        blend,
    );
    (host_display_radius, orbit_scale)
}
