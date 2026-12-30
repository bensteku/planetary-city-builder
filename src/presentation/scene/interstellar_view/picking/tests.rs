use super::resolve_marker_hit;
use crate::universe::{BodyId, SystemId};

#[test]
fn overlapping_hits_choose_nearest_projected_center_before_stable_id() {
    let farther_lower_id = (4.0, SystemId(1), BodyId::star(SystemId(1)));
    let nearer_higher_id = (1.0, SystemId(9), BodyId::star(SystemId(9)));

    assert_eq!(
        resolve_marker_hit([farther_lower_id, nearer_higher_id]),
        Some((SystemId(9), BodyId::star(SystemId(9))))
    );
}

#[test]
fn equal_distance_hits_resolve_by_system_then_body_id_independent_of_iteration_order() {
    let system_two_star = (2.0, SystemId(2), BodyId::star(SystemId(2)));
    let system_one_companion = (2.0, SystemId(1), BodyId::star_companion(SystemId(1), 0));
    let system_one_star = (2.0, SystemId(1), BodyId::star(SystemId(1)));

    assert_eq!(
        resolve_marker_hit([system_two_star, system_one_companion, system_one_star]),
        Some((SystemId(1), BodyId::star(SystemId(1))))
    );
    assert_eq!(
        resolve_marker_hit([system_one_star, system_one_companion, system_two_star]),
        Some((SystemId(1), BodyId::star(SystemId(1))))
    );
    assert!(resolve_marker_hit([]).is_none());
}
