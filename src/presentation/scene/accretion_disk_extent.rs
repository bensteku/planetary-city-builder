use super::{appearance::AccretionDiskVisualProfile, state::PresentationState};
use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{BodyKind, BodyRecord, OrbitalPosition};
use bevy::prelude::Query;

/// Fraction of the remaining planetary periapsis-to-surface gap usable by a display-only disk
/// envelope; input and output are system-scene display units.
const PLANET_SURFACE_CLEARANCE_FRACTION: f32 = 0.85;

pub(super) fn update_accretion_disk_display_extents(
    display_scale: &DisplayScale,
    context_spacing_scale: f32,
    presentation: &mut PresentationState,
    body_records: &Query<&BodyRecord>,
) {
    for center_index in 0..presentation.bodies.len() {
        let Some(profile) = presentation.bodies[center_index]
            .accretion_disk
            .as_ref()
            .map(|disk| disk.profile)
        else {
            continue;
        };
        let Ok(center) = body_records.get(presentation.bodies[center_index].domain_entity) else {
            continue;
        };
        let Some(disk) = center.accretion_disk else {
            continue;
        };
        let Some(source_radius) = presentation.display_radii.get(center_index).copied() else {
            continue;
        };
        let nearest_planet_surface_periapsis = nearest_planet_surface_periapsis_display_units(
            center_index,
            center.id,
            display_scale,
            context_spacing_scale,
            presentation,
            body_records,
        );
        let outer_radius_display_units = rendered_outer_radius_display_units(
            profile,
            disk.outer_radius_m,
            display_scale,
            presentation.system_pan_radius,
            source_radius,
            nearest_planet_surface_periapsis,
        );
        if outer_radius_display_units.is_finite() && outer_radius_display_units > 0.0 {
            if let Some(disk_presentation) =
                presentation.bodies[center_index].accretion_disk.as_mut()
            {
                disk_presentation.outer_radius_display_units = outer_radius_display_units;
            }
        }
    }
}

fn nearest_planet_surface_periapsis_display_units(
    center_index: usize,
    center_id: crate::universe::BodyId,
    display_scale: &DisplayScale,
    context_spacing_scale: f32,
    presentation: &PresentationState,
    body_records: &Query<&BodyRecord>,
) -> Option<f32> {
    let mut nearest = f32::INFINITY;
    for (planet_index, planet_link) in presentation.bodies.iter().enumerate() {
        if planet_link.parent_index != Some(center_index)
            || !matches!(planet_link.kind, BodyKind::RockyPlanet | BodyKind::GasGiant)
        {
            continue;
        }
        let Ok(planet) = body_records.get(planet_link.domain_entity) else {
            continue;
        };
        if planet.parent != Some(center_id) {
            continue;
        }
        let Some(orbit) = planet.orbit else {
            continue;
        };
        let periapsis_m = orbit.semi_major_axis_m * (1.0 - orbit.eccentricity);
        if !periapsis_m.is_finite() || periapsis_m <= 0.0 {
            continue;
        }
        let periapsis_offset = OrbitalPosition {
            x_m: periapsis_m,
            y_m: 0.0,
            z_m: 0.0,
        };
        let mapped_periapsis = display_scale
            .map_orbital_offset_blended(
                periapsis_offset,
                planet.kind,
                0.0,
                planet_link.presentation_radius,
                display_scale.blend(),
            )
            .length()
            * planet_link.local_orbit_display_scale
            * context_spacing_scale;
        let planet_radius = presentation
            .display_radii
            .get(planet_index)
            .copied()
            .unwrap_or(planet_link.presentation_radius);
        let surface_clearance = mapped_periapsis - planet_radius;
        if surface_clearance.is_finite() && surface_clearance > 0.0 {
            nearest = nearest.min(surface_clearance);
        }
    }
    nearest.is_finite().then_some(nearest)
}

fn rendered_outer_radius_display_units(
    profile: AccretionDiskVisualProfile,
    physical_outer_radius_m: f64,
    display_scale: &DisplayScale,
    system_pan_radius_display_units: f32,
    source_radius_display_units: f32,
    nearest_planet_surface_periapsis_display_units: Option<f32>,
) -> f32 {
    let physical_outer_radius_display_units = display_scale
        .map_orbital_offset_blended(
            OrbitalPosition {
                x_m: physical_outer_radius_m,
                y_m: 0.0,
                z_m: 0.0,
            },
            BodyKind::RockyPlanet,
            0.0,
            source_radius_display_units,
            display_scale.blend(),
        )
        .length();
    let desired_display_radius = profile
        .outer_radius_display_units(system_pan_radius_display_units, source_radius_display_units);
    let visible_limit = nearest_planet_surface_periapsis_display_units
        .map(|clearance| clearance * PLANET_SURFACE_CLEARANCE_FRACTION)
        .unwrap_or(desired_display_radius);
    let presentation_outer_radius = desired_display_radius
        .min(visible_limit.max(physical_outer_radius_display_units))
        .max(physical_outer_radius_display_units);
    let physical_weight = display_scale.mode_weight(ScaleMode::Physical);
    presentation_outer_radius
        + (physical_outer_radius_display_units - presentation_outer_radius) * physical_weight
}

#[cfg(test)]
mod tests;
