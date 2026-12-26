use super::{
    PRESENTATION_CLEARANCE_GAP_FRACTION, PRESENTATION_CLEARANCE_MIN_GAP,
    orbit_clearance_layout_key, required_lane_scale, take_layout_children_scratch,
};
use crate::presentation::scene::state::{LayoutChild, LayoutNode, PresentationState};
use crate::presentation::{DisplayScale, ScaleMode};
use crate::universe::{BodyKind, GenerationConfig, SystemId, generate_system};
use bevy::math::DVec3;

#[test]
fn expanded_lane_clears_the_previous_rendered_envelope() {
    let previous_edge = 3.0;
    let previous_extent = 0.8;
    let child_extent = 0.4;
    let periapsis = 2.0;
    let scale = required_lane_scale(previous_edge, previous_extent, child_extent, periapsis);
    let gap = ((previous_extent + child_extent) * PRESENTATION_CLEARANCE_GAP_FRACTION)
        .max(PRESENTATION_CLEARANCE_MIN_GAP);

    assert!(scale * periapsis - child_extent >= previous_edge + gap - 1.0e-5);
    assert!(scale >= 1.0);
}

#[test]
fn already_clear_lane_is_not_expanded() {
    assert_eq!(required_lane_scale(1.0, 0.4, 0.3, 10.0), 1.0);
}

#[test]
fn layout_cache_tracks_presentation_blend_but_ignores_unused_blend_modes() {
    let mut display_scale = DisplayScale::default();
    let adaptive_key = orbit_clearance_layout_key(&display_scale);
    display_scale.set_mode(ScaleMode::Physical);
    display_scale.advance(0.5, 1.0, false);
    assert_eq!(
        orbit_clearance_layout_key(&display_scale),
        (ScaleMode::Physical, 0)
    );

    display_scale.set_mode(ScaleMode::Presentation);
    let presentation_key = orbit_clearance_layout_key(&display_scale);
    display_scale.advance(0.1, 1.0, false);
    assert_ne!(orbit_clearance_layout_key(&display_scale), presentation_key);
    assert_ne!(presentation_key, adaptive_key);
}

#[test]
fn layout_scratch_rebuild_clears_old_edges_and_reuses_its_allocation() {
    let mut presentation = PresentationState::default();
    presentation.layout_children.push(LayoutChild {
        parent: LayoutNode::Frame(0),
        node: LayoutNode::Body(0),
        semi_major_axis_m: 1.0,
    });
    let previous_capacity = presentation.layout_children.capacity();

    let children = take_layout_children_scratch(&mut presentation);

    assert!(children.is_empty());
    assert_eq!(children.capacity(), previous_capacity);
}

#[test]
fn compressed_minor_moons_do_not_overlap_in_the_default_system_sample() {
    let system = generate_system(SystemId(0), 42, &GenerationConfig::default())
        .expect("default sample system should generate");
    let mut display_scale = DisplayScale::default();
    display_scale.set_mode(ScaleMode::Presentation);
    let sample_times_s = [0.0, 86_400.0, 31_557_600.0, 3.155_76e9];

    for host in &system.bodies {
        let minor_moons: Vec<_> = system
            .bodies
            .iter()
            .filter(|moon| moon.kind == BodyKind::MinorMoon && moon.parent == Some(host.id))
            .collect();
        if minor_moons.len() < 2 {
            continue;
        }
        let host_display_radius = display_scale.map_body_radius(host.radius_m, host.kind);
        let host_display_per_meter = f64::from(host_display_radius) / host.radius_m;

        for time_s in sample_times_s {
            let mapped_moons: Vec<_> = minor_moons
                .iter()
                .map(|moon| {
                    let orbit = moon.orbit.expect("minor moon should have an orbit");
                    let offset = orbit
                        .position_at_seconds(host.mass_kg, moon.mass_kg, time_s)
                        .expect("generated minor-moon orbit should evaluate");
                    let position =
                        DVec3::new(offset.x_m, offset.y_m, offset.z_m) * host_display_per_meter;
                    // Cover irregular minor-body shapes beyond the nominal spherical radius.
                    let radius = f64::from(
                        display_scale.map_body_radius(moon.radius_m, BodyKind::MinorMoon),
                    ) * 2.5;
                    (moon.id, position, radius)
                })
                .collect();

            for (index, (first_id, first_position, first_radius)) in mapped_moons.iter().enumerate()
            {
                for (second_id, second_position, second_radius) in
                    mapped_moons.iter().skip(index + 1)
                {
                    assert!(
                        first_position.distance(*second_position) >= first_radius + second_radius,
                        "minor moons {first_id} and {second_id} overlap around {} at {time_s}s",
                        host.id,
                    );
                }
            }
        }
    }
}
