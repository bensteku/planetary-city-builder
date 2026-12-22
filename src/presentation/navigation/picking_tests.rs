use super::*;
use crate::universe::{BodyPath, SystemId};
use bevy::math::DVec3;

fn body_id(index: u8) -> BodyId {
    BodyId::planet(SystemId(1), index)
}

#[test]
fn exact_ray_hits_choose_nearest_body_even_if_another_hit_is_larger() {
    let candidates = [
        PickCandidate {
            body_id: body_id(0),
            center: Vec3::new(0.0, 0.0, -5.0),
            radius: 1.0,
        },
        PickCandidate {
            body_id: body_id(1),
            center: Vec3::new(0.0, 0.0, -10.0),
            radius: 3.0,
        },
    ];
    let selected = pick_body(
        PickRay {
            origin: Vec3::ZERO,
            direction: -Vec3::Z,
        },
        candidates.into_iter(),
        720.0,
        std::f32::consts::FRAC_PI_4,
        8.0,
    );

    assert_eq!(selected, Some(body_id(0)));
}

#[test]
fn screen_tolerance_can_select_a_subpixel_moon_without_enlarging_its_visual_radius() {
    let moon = PickCandidate {
        body_id: BodyId {
            system: SystemId(1),
            path: BodyPath::Moon {
                planet_index: 1,
                moon_index: 0,
            },
        },
        center: Vec3::new(1.0, 0.0, -180.0),
        radius: 0.12,
    };
    let selected = pick_body(
        PickRay {
            origin: Vec3::ZERO,
            direction: -Vec3::Z,
        },
        std::iter::once(moon),
        720.0,
        std::f32::consts::FRAC_PI_4,
        8.0,
    );

    assert_eq!(selected, Some(moon.body_id));
}

#[test]
fn physical_picking_keeps_the_same_body_after_system_origin_translation() {
    let origin_m = DVec3::new(9.0e16, -2.0e16, 5.0e15);
    let system_translation_m = DVec3::new(4.0e16, -8.0e15, 2.0e15);
    let relative_centers_m = [DVec3::new(0.0, 0.0, -1.0e11), DVec3::new(0.0, 0.0, -2.0e11)];
    let make_candidates = |translation_m: DVec3| {
        let render_origin_m = origin_m + translation_m;
        relative_centers_m
            .into_iter()
            .enumerate()
            .map(|(index, relative_center_m)| PickCandidate {
                body_id: body_id(index as u8),
                center: ((render_origin_m + relative_center_m - render_origin_m)
                    / crate::presentation::DisplayScale::METERS_PER_DISPLAY_UNIT)
                    .as_vec3(),
                radius: 1.0,
            })
            .collect::<Vec<_>>()
    };
    let local_candidates = make_candidates(DVec3::ZERO);
    let translated_local_candidates = make_candidates(system_translation_m);
    let ray = PickRay {
        origin: Vec3::ZERO,
        direction: -Vec3::Z,
    };

    let original_pick = pick_body(ray, local_candidates.into_iter(), 720.0, 0.8, 8.0);
    let translated_pick = pick_body(
        ray,
        translated_local_candidates.into_iter(),
        720.0,
        0.8,
        8.0,
    );

    assert_eq!(original_pick, Some(body_id(0)));
    assert_eq!(translated_pick, original_pick);
}
