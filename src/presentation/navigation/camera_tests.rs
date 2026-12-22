use super::*;
use crate::universe::SystemId;

fn body_id(index: u8) -> BodyId {
    BodyId::planet(SystemId(1), index)
}

fn focus_target(index: u8, distance: f32) -> FocusTarget {
    FocusTarget {
        body_id: body_id(index),
        anchor_body_id: body_id(index),
        target_offset: Vec3::ZERO,
        yaw_rad: 0.0,
        pitch_rad: 0.0,
        distance,
        minimum_distance: 0.5,
    }
}

#[test]
fn camera_pose_orbits_around_the_ecliptic_normal_and_pans_in_its_screen_plane() {
    let mut pose = CameraPose::overview_default();
    let initial_elevation = pose.pitch_rad;
    let initial_position = pose.transform(DVec3::ZERO).translation;
    pose.orbit(Vec2::new(-320.0, 0.0), Vec2::new(1280.0, 720.0));
    let camera_transform = pose.transform(DVec3::ZERO);
    let turned_position = camera_transform.translation;
    let (screen_right, screen_up) = pose.screen_axes();
    assert!(pose.yaw_rad > 0.0);
    assert_eq!(pose.pitch_rad, initial_elevation);
    assert!((turned_position.z - initial_position.z).abs() < 1.0e-5);
    assert!((camera_transform.rotation * Vec3::X).abs_diff_eq(screen_right, 1.0e-5));
    assert!((camera_transform.rotation * Vec3::Y).abs_diff_eq(screen_up, 1.0e-5));

    pose.orbit(Vec2::new(0.0, 90.0), Vec2::new(1280.0, 720.0));
    assert!(pose.pitch_rad > initial_elevation);

    let translation = pose.pan(Vec2::new(20.0, -10.0), 720.0);
    assert_ne!(translation, Vec3::ZERO);
    assert_eq!(pose.target, translation.as_dvec3());
}

#[test]
fn focus_retargets_from_current_pose_and_return_restores_overview() {
    let mut navigation = NavigationState::default();
    let overview = navigation.pose;
    navigation.start_focus(focus_target(0, 4.0));
    navigation.advance(0.35, Some(DVec3::new(10.0, 0.0, 0.0)));
    let interrupted_pose = navigation.pose;
    navigation.start_focus(focus_target(1, 5.0));
    assert_eq!(navigation.mode, NavigationMode::Focusing);
    assert_eq!(navigation.pose, interrupted_pose);
    navigation.advance(1.0, Some(DVec3::new(20.0, 0.0, 0.0)));
    assert_eq!(navigation.mode, NavigationMode::Focused);
    assert_eq!(navigation.pose.target, DVec3::new(20.0, 0.0, 0.0));

    navigation.return_to_overview();
    navigation.advance(1.0, None);
    assert_eq!(navigation.mode, NavigationMode::Overview);
    assert_eq!(navigation.pose, overview);
}

#[test]
fn focus_transition_interpolates_distance_logarithmically() {
    let from = CameraPose {
        distance: 100.0,
        ..CameraPose::overview_default()
    };
    let to = CameraPose {
        distance: 1.0,
        ..CameraPose::overview_default()
    };

    assert!((from.interpolate(to, 0.5).distance - 10.0).abs() < 1.0e-5);
}

#[test]
fn focused_camera_tracks_time_updates_and_missing_targets_return_safely() {
    let mut navigation = NavigationState::default();
    navigation.start_focus(focus_target(0, 4.0));
    navigation.advance(1.0, Some(DVec3::ZERO));
    navigation.advance(0.1, Some(DVec3::new(4.0, 2.0, 0.0)));
    assert_eq!(navigation.pose.target, DVec3::new(4.0, 2.0, 0.0));

    navigation.advance(0.1, None);
    assert_eq!(navigation.mode, NavigationMode::Returning);
    navigation.advance(1.0, None);
    assert_eq!(navigation.mode, NavigationMode::Overview);
}

#[test]
fn focused_pan_uses_camera_displacement_not_absolute_position_as_correction() {
    let pan_delta = Vec2::new(12.0, -6.0);
    let viewport_height = 1_080.0;
    let mut origin_navigation = NavigationState::default();
    origin_navigation.start_focus(FocusTarget {
        target_offset: Vec3::ZERO,
        ..focus_target(0, 4.0)
    });
    origin_navigation.advance(1.0, Some(DVec3::ZERO));
    let origin_target_before = origin_navigation.pose.target;
    origin_navigation.pan(
        pan_delta,
        viewport_height,
        Some(DVec3::ZERO),
        DVec3::ZERO,
        100.0,
        std::iter::empty(),
    );
    let expected_target_delta = origin_navigation.pose.target - origin_target_before;

    let anchor = DVec3::new(50.0, -40.0, 10.0);
    let mut navigation = NavigationState::default();
    navigation.start_focus(FocusTarget {
        target_offset: Vec3::ZERO,
        ..focus_target(0, 4.0)
    });
    navigation.advance(1.0, Some(anchor));
    let target_before = navigation.pose.target;
    let camera_before = navigation.pose.transform(DVec3::ZERO).translation;

    navigation.pan(
        pan_delta,
        viewport_height,
        Some(anchor),
        DVec3::ZERO,
        100.0,
        std::iter::empty(),
    );

    let target_delta = navigation.pose.target - target_before;
    let camera_delta = navigation.pose.transform(DVec3::ZERO).translation - camera_before;
    assert!(target_delta.is_finite());
    assert!(target_delta.length() > 0.0);
    assert!(target_delta.abs_diff_eq(expected_target_delta, 1.0e-5));
    assert!(camera_delta.abs_diff_eq(target_delta.as_vec3(), 1.0e-5));
}

#[test]
fn user_input_interrupts_focus_without_a_camera_target_jump() {
    let mut navigation = NavigationState::default();
    navigation.start_focus(focus_target(0, 4.0));
    let anchor = DVec3::new(10.0, 0.0, 0.0);
    navigation.advance(0.3, Some(anchor));
    let target_before_input = navigation.pose.target;

    navigation.orbit(Vec2::new(30.0, 0.0), Vec2::new(1280.0, 720.0), Some(anchor));
    assert_eq!(navigation.pose.target, target_before_input);
    assert_eq!(navigation.mode, NavigationMode::Focused);

    let moved_anchor = DVec3::new(12.0, 1.0, 0.0);
    navigation.advance(0.1, Some(moved_anchor));
    assert!(
        (navigation.pose.target - moved_anchor).abs_diff_eq(target_before_input - anchor, 1.0e-6)
    );
}

#[test]
fn camera_local_transform_is_invariant_under_system_translation_and_rebasing() {
    let system_translation = DVec3::new(9.0e16, -2.0e16, 5.0e15);
    let relative_target = DVec3::new(32_768.0, -16_384.0, 8_192.0);
    let pose = CameraPose {
        target: system_translation + relative_target,
        yaw_rad: 0.7,
        pitch_rad: -0.2,
        distance: 18.0,
    };
    let translated_pose = CameraPose {
        target: pose.target + system_translation,
        ..pose
    };
    let first = pose.transform(system_translation);
    let translated = translated_pose.transform(system_translation * 2.0);

    assert!(
        first
            .translation
            .abs_diff_eq(translated.translation, 1.0e-5)
    );
    assert!(first.rotation.abs_diff_eq(translated.rotation, 1.0e-6));
}

#[test]
fn focus_keeps_the_same_body_and_local_view_after_rebasing() {
    let system_translation = DVec3::new(9.0e6, -2.0e6, 5.0e5);
    let anchor_relative_to_origin = DVec3::new(30.0, -18.0, 6.0);
    let initial_target_relative_to_origin = DVec3::new(-120.0, 45.0, 12.0);
    let mut origin_navigation = NavigationState::default();
    origin_navigation.pose.target = initial_target_relative_to_origin;
    origin_navigation.start_focus(focus_target(2, 4.0));
    origin_navigation.advance(1.0, Some(anchor_relative_to_origin));

    let mut translated_navigation = NavigationState::default();
    translated_navigation.pose.target = system_translation + initial_target_relative_to_origin;
    translated_navigation.start_focus(focus_target(2, 4.0));
    translated_navigation.advance(1.0, Some(system_translation + anchor_relative_to_origin));

    let origin_view = origin_navigation.pose.transform(DVec3::ZERO);
    let translated_view = translated_navigation.pose.transform(system_translation);
    assert_eq!(
        origin_navigation.selected_body,
        translated_navigation.selected_body
    );
    assert!(
        origin_view
            .translation
            .abs_diff_eq(translated_view.translation, 1.0e-5)
    );
    assert!(
        origin_view
            .rotation
            .abs_diff_eq(translated_view.rotation, 1.0e-6)
    );
}

#[test]
fn zoom_is_exponential_and_clamped_to_safe_bounds() {
    let mut pose = CameraPose::overview_default();
    pose.zoom(1.0, OVERVIEW_MIN_DISTANCE);
    let once = pose.distance;
    pose.zoom(1.0, OVERVIEW_MIN_DISTANCE);
    assert!((pose.distance / once - once / 180.0).abs() < 1.0e-5);

    pose.zoom(10_000.0, OVERVIEW_MIN_DISTANCE);
    assert_eq!(pose.distance, OVERVIEW_MIN_DISTANCE);
    pose.zoom(-10_000.0, OVERVIEW_MIN_DISTANCE);
    assert_eq!(pose.distance, MAX_CAMERA_DISTANCE);
}
