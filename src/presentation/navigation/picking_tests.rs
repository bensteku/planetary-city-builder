use super::*;
use crate::universe::{BodyPath, SystemId};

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
