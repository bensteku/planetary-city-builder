use bevy::{
    math::DVec3,
    prelude::{Vec2, Vec3},
};

use super::{
    CAMERA_FRAME_MARGIN_DU, DEFAULT_CAMERA_PITCH_RAD, DEFAULT_CAMERA_YAW_RAD,
    INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION, INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP,
    InterstellarCamera, MAX_CAMERA_DISTANCE_DU, MIN_CAMERA_DISTANCE_DU, ORBIT_PITCH_LIMIT_RAD,
};
use crate::presentation::scene::interstellar_placement::SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS;

const VIEWPORT_PHYSICAL_PX: Vec2 = Vec2::new(1_280.0, 720.0);
const VERTICAL_FOV_RAD: f32 = std::f32::consts::FRAC_PI_4;

#[test]
fn camera_starts_inside_full_catalog_fit_and_looks_at_its_center() {
    let mut camera = InterstellarCamera::default();
    let (transform, far_plane) = camera.transform(80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);
    let snapshot = camera.snapshot().expect("fit initializes camera state");

    assert_eq!(snapshot.target_du, DVec3::ZERO);
    assert_eq!(snapshot.yaw_rad, DEFAULT_CAMERA_YAW_RAD);
    assert_eq!(snapshot.pitch_rad, DEFAULT_CAMERA_PITCH_RAD);
    let half_vertical_fov = f64::from(VERTICAL_FOV_RAD) * 0.5;
    let full_fit_distance = (80.0 + SYSTEM_MARKER_ENVELOPE_RADIUS_DISPLAY_UNITS)
        / half_vertical_fov.sin()
        + CAMERA_FRAME_MARGIN_DU;
    assert!(snapshot.distance_du > 80.0);
    assert!(snapshot.distance_du < full_fit_distance);
    assert!(
        snapshot.distance_du / full_fit_distance < INTERSTELLAR_CAMERA_CATALOG_FIT_FRACTION + 0.01
    );
    assert!(far_plane > snapshot.distance_du as f32);
    assert!(transform.translation.x < 0.0);
    assert!(transform.translation.z > 0.0);
    assert!(
        transform
            .forward()
            .dot(Vec3::new(1.0, 0.0, -1.0).normalize())
            > 0.999
    );
    assert!((transform.rotation * Vec3::X).dot(-Vec3::Y) > 0.999);
}

#[test]
fn orbit_changes_yaw_and_pitch_within_the_supported_range() {
    let mut camera = InterstellarCamera::default();
    camera.orbit(
        Vec2::new(160.0, 400.0),
        VIEWPORT_PHYSICAL_PX,
        80.0,
        VERTICAL_FOV_RAD,
    );
    let snapshot = camera.snapshot().expect("orbit initializes camera state");

    assert!(
        (snapshot.yaw_rad
            - (DEFAULT_CAMERA_YAW_RAD - std::f64::consts::TAU * 0.125)
                .rem_euclid(std::f64::consts::TAU))
        .abs()
            < 1.0e-12
    );
    assert!((snapshot.pitch_rad - ORBIT_PITCH_LIMIT_RAD).abs() < 1.0e-12);
}

#[test]
fn pan_moves_the_camera_target_in_its_view_plane() {
    let mut camera = InterstellarCamera::default();
    camera.pan(
        Vec2::new(80.0, -40.0),
        VIEWPORT_PHYSICAL_PX,
        80.0,
        VERTICAL_FOV_RAD,
    );
    let snapshot = camera.snapshot().expect("pan initializes camera state");
    let (transform, _) = camera.transform(80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);

    assert!(snapshot.target_du.is_finite());
    assert!(snapshot.target_du.length() > 0.0);
    assert!(
        snapshot
            .target_du
            .as_vec3()
            .dot(transform.forward().as_vec3())
            .abs()
            < 1.0e-4
    );
}

#[test]
fn zoom_is_exponential_and_clamped_to_safe_interstellar_bounds() {
    let mut camera = InterstellarCamera::default();
    let _ = camera.transform(80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);
    let initial_distance = camera
        .snapshot()
        .expect("fit initializes camera state")
        .distance_du;
    camera.zoom(1.0, 80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);
    let zoomed_in = camera.snapshot().expect("zoom initializes camera state");
    assert!(
        (zoomed_in.distance_du
            - initial_distance * (-INTERSTELLAR_CAMERA_LOG_DISTANCE_PER_WHEEL_STEP).exp())
        .abs()
            < 1.0e-10
    );

    camera.zoom(1_000.0, 80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);
    assert_eq!(
        camera
            .snapshot()
            .expect("camera stays initialized")
            .distance_du,
        MIN_CAMERA_DISTANCE_DU
    );
    camera.zoom(-1_000.0, 80.0, VERTICAL_FOV_RAD, 16.0 / 9.0);
    assert_eq!(
        camera
            .snapshot()
            .expect("camera stays initialized")
            .distance_du,
        MAX_CAMERA_DISTANCE_DU
    );
}
