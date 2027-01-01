use super::super::{
    appearance::AccretionDiskMaterial,
    appearance::RingDisplayMaterial,
    state::{
        AccretionDiskProxy, PresentationState, PulsarBeamProxy, RenderProxy, RingProxy, StarLight,
    },
};
use super::InterstellarViewState;
use crate::universe::BodyKind;
use bevy::prelude::*;

/// Dimensionless progress where non-anchor central components begin revealing.
pub(in crate::presentation) const SECONDARY_CENTER_REVEAL_START: f32 = 0.36;
/// Dimensionless progress span used to order secondary centers by system-space extent.
pub(in crate::presentation) const SECONDARY_CENTER_EXTENT_SPAN: f32 = 0.24;
/// Dimensionless transition progress required to reveal a secondary central component.
pub(in crate::presentation) const SECONDARY_CENTER_REVEAL_DURATION: f32 = 0.32;
/// Dimensionless progress where the nearest orbiting bodies begin revealing.
pub(in crate::presentation) const ORBITING_BODY_REVEAL_START: f32 = 0.34;
/// Dimensionless progress span used to order orbiting bodies by nested system extent.
pub(in crate::presentation) const ORBITING_BODY_EXTENT_SPAN: f32 = 0.36;
/// Dimensionless transition progress required to reveal an orbiting body.
pub(in crate::presentation) const ORBITING_BODY_REVEAL_DURATION: f32 = 0.30;
/// Dimensionless progress where minor moons begin revealing after their shared host context.
pub(in crate::presentation) const MINOR_MOON_REVEAL_START: f32 = 0.52;
/// Dimensionless transition progress span used to spread minor-moon reveals by system extent.
pub(in crate::presentation) const MINOR_MOON_EXTENT_SPAN: f32 = 0.18;
/// Dimensionless transition progress required to reveal a minor moon.
pub(in crate::presentation) const MINOR_MOON_REVEAL_DURATION: f32 = 0.24;
/// Dimensionless progress offset from a body's reveal start; negative starts the orbit first.
pub(in crate::presentation) const ORBIT_INDICATOR_REVEAL_DELAY: f32 = -0.18;
/// Dimensionless transition progress required to reveal an orbit indicator.
pub(in crate::presentation) const ORBIT_INDICATOR_REVEAL_DURATION: f32 = 0.48;
/// Dimensionless progress where disks without an interstellar representation begin fading in.
pub(in crate::presentation) const ACCRETION_DISK_REVEAL_START: f32 = 0.82;
/// Dimensionless progress span for disks without an interstellar representation to fade in.
pub(in crate::presentation) const ACCRETION_DISK_REVEAL_DURATION: f32 = 0.18;

impl InterstellarViewState {
    pub(in crate::presentation::scene) fn transition_reveal_progress(&self) -> Option<f32> {
        if self.is_interstellar() {
            return None;
        }
        let lock = self.system_lock?;
        (lock.driver.is_some() || self.system_camera_bridge_active || lock.approach_progress > 0.0)
            .then_some(lock.approach_progress.clamp(0.0, 1.0))
    }

    pub(in crate::presentation::scene) fn body_reveal_weight(
        &self,
        body_id: crate::universe::BodyId,
        kind: BodyKind,
        radial_extent: f32,
        total_extent: f32,
    ) -> f32 {
        let Some(progress) = self.transition_reveal_progress() else {
            return 1.0;
        };
        if kind.is_system_center() && self.marker_represents_center(body_id) {
            return 1.0;
        }

        let extent_fraction = normalized_extent_fraction(radial_extent, total_extent);
        reveal_weight(
            progress,
            body_reveal_start(kind, extent_fraction),
            body_reveal_duration(kind),
        )
    }

    pub(in crate::presentation::scene) fn orbit_indicator_reveal_weight(
        &self,
        body_id: crate::universe::BodyId,
        kind: BodyKind,
        radial_extent: f32,
        total_extent: f32,
    ) -> f32 {
        let Some(progress) = self.transition_reveal_progress() else {
            return 1.0;
        };
        let extent_fraction = normalized_extent_fraction(radial_extent, total_extent);
        let body_start = if kind.is_system_center() && self.marker_represents_center(body_id) {
            0.0
        } else {
            body_reveal_start(kind, extent_fraction)
        };
        reveal_weight(
            progress,
            orbit_indicator_reveal_start(body_start),
            ORBIT_INDICATOR_REVEAL_DURATION,
        )
    }

    pub(in crate::presentation::scene) fn frame_orbit_indicator_reveal_weight(
        &self,
        radial_extent: f32,
        total_extent: f32,
    ) -> f32 {
        let Some(progress) = self.transition_reveal_progress() else {
            return 1.0;
        };
        let extent_fraction = normalized_extent_fraction(radial_extent, total_extent);
        reveal_weight(
            progress,
            orbit_indicator_reveal_start(
                ORBITING_BODY_REVEAL_START + extent_fraction * ORBITING_BODY_EXTENT_SPAN,
            ),
            ORBIT_INDICATOR_REVEAL_DURATION,
        )
    }

    pub(in crate::presentation::scene) fn accretion_disk_full_size_weight(&self) -> f32 {
        let Some(progress) = self.transition_reveal_progress() else {
            return 1.0;
        };
        reveal_weight(
            progress,
            ACCRETION_DISK_REVEAL_START,
            ACCRETION_DISK_REVEAL_DURATION,
        )
    }

    pub(in crate::presentation::scene) fn system_size_transition_weight(&self) -> f32 {
        self.transition_reveal_progress().map_or(1.0, |progress| {
            let camera_progress =
                super::super::transition_blend::camera_pullback_progress(progress);
            camera_progress * camera_progress * (3.0 - 2.0 * camera_progress)
        })
    }

    /// Handoff weight for a system disk whose central body has an interstellar disk proxy.
    pub(in crate::presentation::scene) fn accretion_disk_handoff_weight(
        &self,
        body_id: crate::universe::BodyId,
    ) -> f32 {
        if self.locked_marker_component_radius(body_id).is_none() {
            return self.accretion_disk_full_size_weight();
        }
        let Some(progress) = self.transition_reveal_progress() else {
            return 1.0;
        };
        reveal_weight(
            progress,
            0.0,
            super::super::transition_blend::SELECTED_SYSTEM_MARKER_FADE_END_PROGRESS,
        )
    }

    pub(in crate::presentation::scene) fn marker_matched_center_scale(
        &self,
        body_id: crate::universe::BodyId,
        body_radius_display_units: f32,
        presentation: &PresentationState,
    ) -> f32 {
        if !body_radius_display_units.is_finite() || body_radius_display_units <= 0.0 {
            return 1.0;
        }
        let Some(matched_radius) = self
            .locked_marker_component_radius(body_id)
            .zip(super::system_display_units_per_interstellar_du(
                presentation,
            ))
            .map(|(marker_radius_du, system_units_per_marker_du)| {
                marker_radius_du * system_units_per_marker_du
            })
        else {
            return 1.0;
        };
        let size_progress = self.system_size_transition_weight();
        let radius = matched_radius + (body_radius_display_units - matched_radius) * size_progress;
        (radius / body_radius_display_units).max(f32::EPSILON)
    }

    pub(in crate::presentation::scene) fn accretion_disk_transition_outer_radius(
        &self,
        body_id: crate::universe::BodyId,
        full_outer_radius_display_units: f32,
        presentation: &PresentationState,
    ) -> f32 {
        if !full_outer_radius_display_units.is_finite() || full_outer_radius_display_units <= 0.0 {
            return full_outer_radius_display_units;
        }
        let Some(marker_outer_radius) = self
            .locked_marker_component_radius(body_id)
            .zip(super::system_display_units_per_interstellar_du(
                presentation,
            ))
            .map(|(marker_radius_du, system_units_per_marker_du)| {
                marker_radius_du
                    * system_units_per_marker_du
                    * super::super::accretion_disk_setup::INTERSTELLAR_DISK_EXTENT_IN_BODY_RADII
            })
        else {
            return full_outer_radius_display_units;
        };
        marker_outer_radius
            + (full_outer_radius_display_units - marker_outer_radius)
                * self.system_size_transition_weight()
    }

    fn marker_represents_center(&self, body_id: crate::universe::BodyId) -> bool {
        let Some(system_id) = self.system_lock.map(|lock| lock.system_id) else {
            return false;
        };
        let Some(marker) = self
            .marker_records
            .iter()
            .find(|marker| marker.system_id == system_id)
        else {
            return false;
        };
        match &marker.composition {
            super::super::appearance::SystemCenterMarkerComposition::Single(component)
            | super::super::appearance::SystemCenterMarkerComposition::DominantRepresentative(
                component,
            ) => component.body_id == body_id,
            super::super::appearance::SystemCenterMarkerComposition::Compressed(components) => {
                components
                    .iter()
                    .any(|component| component.body_id == body_id)
            }
        }
    }
}

pub(in crate::presentation::scene) fn apply_system_content_reveal(
    presentation: Res<PresentationState>,
    view_state: Res<InterstellarViewState>,
    mut accretion_disk_materials: ResMut<Assets<AccretionDiskMaterial>>,
    mut ring_materials: ResMut<Assets<RingDisplayMaterial>>,
    mut body_proxies: Query<
        (&mut Transform, &mut Visibility),
        (
            With<RenderProxy>,
            Without<RingProxy>,
            Without<PulsarBeamProxy>,
            Without<AccretionDiskProxy>,
        ),
    >,
    mut ring_proxies: Query<
        &mut Visibility,
        (
            With<RingProxy>,
            Without<RenderProxy>,
            Without<PulsarBeamProxy>,
            Without<AccretionDiskProxy>,
        ),
    >,
    mut beam_proxies: Query<
        (&mut Transform, &mut Visibility),
        (
            With<PulsarBeamProxy>,
            Without<RenderProxy>,
            Without<RingProxy>,
            Without<AccretionDiskProxy>,
        ),
    >,
    mut disk_proxies: Query<
        &mut Visibility,
        (
            With<AccretionDiskProxy>,
            Without<RenderProxy>,
            Without<RingProxy>,
            Without<PulsarBeamProxy>,
        ),
    >,
    mut star_lights: Query<(&StarLight, &mut PointLight)>,
) {
    if view_state.transition_reveal_progress().is_none() {
        return;
    }

    let total_extent = presentation.system_pan_radius;
    for (index, body) in presentation.bodies.iter().enumerate() {
        let radial_extent = presentation
            .orbit_bounds
            .get(index)
            .copied()
            .unwrap_or_else(|| {
                presentation
                    .system_display_positions
                    .get(index)
                    .map_or(body.presentation_radius, |position| {
                        position.length() as f32 + body.presentation_radius
                    })
            });
        let reveal =
            view_state.body_reveal_weight(body.body_id, body.kind, radial_extent, total_extent);
        // A central body can remain continuously visible while its full-size disk waits for handoff.
        if let Some(disk) = &body.accretion_disk {
            let disk_reveal = view_state.accretion_disk_handoff_weight(body.body_id);
            if let Some(mut material) = accretion_disk_materials.get_mut(&disk.material) {
                material.extension.params.timing.z = disk_reveal;
            }
            if let Ok(mut visibility) = disk_proxies.get_mut(disk.proxy_entity) {
                set_reveal_visibility(&mut visibility, disk_reveal);
            }
        }
        if let Ok((mut transform, mut visibility)) = body_proxies.get_mut(body.proxy_entity) {
            let display_radius = presentation
                .display_radii
                .get(index)
                .copied()
                .unwrap_or(0.0);
            transform.scale *=
                view_state.marker_matched_center_scale(body.body_id, display_radius, &presentation);
            if reveal < 1.0 {
                transform.scale *= reveal;
                set_reveal_visibility(&mut visibility, reveal);
            }
        }
        if reveal >= 1.0 {
            continue;
        }
        if let Some(beam) = &body.pulsar_beam
            && let Ok((mut transform, mut visibility)) = beam_proxies.get_mut(beam.proxy_entity)
        {
            transform.scale *= reveal;
            set_reveal_visibility(&mut visibility, reveal);
        }
    }

    for ring in &presentation.rings {
        let Some(body) = presentation.bodies.get(ring.body_index) else {
            continue;
        };
        let radial_extent = presentation
            .orbit_bounds
            .get(ring.body_index)
            .copied()
            .unwrap_or(total_extent);
        let reveal =
            view_state.body_reveal_weight(body.body_id, body.kind, radial_extent, total_extent);
        if let Some(mut material) = ring_materials.get_mut(&ring.material) {
            material.extension.params.color.w = reveal;
        }
        if let Ok(mut visibility) = ring_proxies.get_mut(ring.proxy_entity) {
            *visibility = if reveal <= f32::EPSILON {
                Visibility::Hidden
            } else {
                Visibility::Visible
            };
        }
        if reveal >= 1.0 {
            continue;
        }
    }

    for (star_light, mut light) in &mut star_lights {
        let Some((index, body)) = presentation
            .bodies
            .iter()
            .enumerate()
            .find(|(_, body)| body.body_id == star_light.body_id)
        else {
            continue;
        };
        let radial_extent = presentation
            .orbit_bounds
            .get(index)
            .copied()
            .unwrap_or(total_extent);
        light.intensity *=
            view_state.body_reveal_weight(body.body_id, body.kind, radial_extent, total_extent);
    }
}

fn set_reveal_visibility(visibility: &mut Visibility, reveal: f32) {
    *visibility = if reveal <= f32::EPSILON {
        Visibility::Hidden
    } else {
        Visibility::Visible
    };
}

fn normalized_extent_fraction(radial_extent: f32, total_extent: f32) -> f32 {
    if radial_extent.is_finite() && total_extent.is_finite() && total_extent > 0.0 {
        (radial_extent / total_extent).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn body_reveal_start(kind: BodyKind, extent_fraction: f32) -> f32 {
    if kind.is_system_center() {
        SECONDARY_CENTER_REVEAL_START + extent_fraction * SECONDARY_CENTER_EXTENT_SPAN
    } else if kind == BodyKind::MinorMoon {
        MINOR_MOON_REVEAL_START + extent_fraction * MINOR_MOON_EXTENT_SPAN
    } else {
        ORBITING_BODY_REVEAL_START + extent_fraction * ORBITING_BODY_EXTENT_SPAN
    }
}

fn body_reveal_duration(kind: BodyKind) -> f32 {
    if kind.is_system_center() {
        SECONDARY_CENTER_REVEAL_DURATION
    } else if kind == BodyKind::MinorMoon {
        MINOR_MOON_REVEAL_DURATION
    } else {
        ORBITING_BODY_REVEAL_DURATION
    }
}

fn reveal_weight(progress: f32, start_progress: f32, duration: f32) -> f32 {
    let amount = ((progress - start_progress) / duration).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn orbit_indicator_reveal_start(body_start_progress: f32) -> f32 {
    (body_start_progress + ORBIT_INDICATOR_REVEAL_DELAY).clamp(0.0, 1.0)
}
