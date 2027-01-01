mod render;

use super::{
    interstellar_view::InterstellarViewState,
    state::{PrimaryWindowSingle, SystemCamera},
};
use crate::presentation::navigation::NavigationState;
use bevy::{
    prelude::*,
    render::{
        RenderApp,
        extract_component::{ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin},
        render_resource::ShaderType,
    },
};

const MAX_BETA: f32 = 0.82;
const ATTACK_RATE_PER_SECOND: f32 = 16.0;
const RELEASE_RATE_PER_SECOND: f32 = 4.8;
const SYSTEM_LOG_ZOOM_SENSITIVITY: f32 = 0.34;
const INTERSTELLAR_SPEED_SENSITIVITY: f32 = 0.42;
const TRANSITION_WARP_SENSITIVITY: f32 = 0.72;
const CHROMA_STRENGTH: f32 = 0.011;
const DOPPLER_GAIN: f32 = 0.95;

/// Screen-space relativistic Doppler color-shift uniforms extracted to the render world.
#[derive(Component, Clone, Copy, Default, ExtractComponent, ShaderType)]
#[extract_app(RenderApp)]
pub(super) struct DopplerShiftSettings {
    /// `x`: signed beta (`> 0` blueshift zooming in, `< 0` redshift zooming out),
    /// `y`: viewport aspect ratio, `z`: chroma strength, `w`: gain.
    pub(super) params: Vec4,
}

/// Inspectable main-world relativistic camera velocity state.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(in crate::presentation) struct DopplerShiftTelemetry {
    pub(in crate::presentation) beta: f32,
}

#[derive(Default)]
struct DopplerMotionTracker {
    prev_system_distance: Option<f32>,
    prev_camera_pos: Option<Vec3>,
    prev_transition_progress: Option<f32>,
    prev_interstellar: Option<bool>,
    smoothed_beta: f32,
}

pub(super) struct DopplerShiftPlugin;

impl Plugin for DopplerShiftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DopplerShiftTelemetry>()
            .add_plugins(ExtractComponentPlugin::<DopplerShiftSettings>::default())
            .add_plugins(UniformComponentPlugin::<DopplerShiftSettings>::default())
            .add_systems(
                Update,
                update_doppler_shift
                    .after(super::navigation::update_navigation_camera)
                    .before(super::orbit_visuals::update_orbit_visuals),
            );

        render::configure(app);
    }
}

fn update_doppler_shift(
    time: Res<Time<Real>>,
    navigation: Res<NavigationState>,
    view_state: Res<InterstellarViewState>,
    window: PrimaryWindowSingle,
    mut telemetry: ResMut<DopplerShiftTelemetry>,
    mut tracker: Local<DopplerMotionTracker>,
    camera: Single<(&Camera, &Transform, &mut DopplerShiftSettings), With<SystemCamera>>,
) {
    let dt = time.delta_secs().clamp(1.0e-4, 0.1);
    let (camera, camera_transform, mut settings) = camera.into_inner();
    let viewport = camera
        .physical_viewport_size()
        .unwrap_or_else(|| UVec2::new(window.physical_width(), window.physical_height()));
    let aspect = (viewport.x.max(1) as f32) / (viewport.y.max(1) as f32);

    let is_interstellar = view_state.is_interstellar();
    let transition_progress = view_state.source_blend_progress();
    let view_switched = tracker
        .prev_interstellar
        .is_some_and(|prev| prev != is_interstellar);

    let mut target_beta = 0.0_f32;

    if let Some(progress) = transition_progress {
        if let Some(prev_progress) = tracker.prev_transition_progress {
            let rate = (progress - prev_progress) / dt;
            // Entering a system (progress increasing) blueshifts; exiting redshifts.
            target_beta = (rate * TRANSITION_WARP_SENSITIVITY).clamp(-MAX_BETA, MAX_BETA);
        }
        tracker.prev_transition_progress = Some(progress);
        tracker.prev_system_distance = None;
        tracker.prev_camera_pos = Some(camera_transform.translation);
    } else if is_interstellar {
        if !view_switched && let Some(prev_pos) = tracker.prev_camera_pos {
            let delta = camera_transform.translation - prev_pos;
            let forward = camera_transform.rotation * Vec3::NEG_Z;
            let forward_delta = delta.dot(forward);
            let ref_dist = camera_transform.translation.length().max(2.0);
            let rel_rate = forward_delta / (dt * ref_dist);
            target_beta = (rel_rate * INTERSTELLAR_SPEED_SENSITIVITY).clamp(-MAX_BETA, MAX_BETA);
        }
        tracker.prev_camera_pos = Some(camera_transform.translation);
        tracker.prev_system_distance = None;
        tracker.prev_transition_progress = None;
    } else {
        let distance = navigation.pose.distance.max(1.0e-5);
        if !view_switched && let Some(prev_dist) = tracker.prev_system_distance {
            // Positive log-zoom rate means zooming IN (approaching -> blueshift).
            let log_rate = -(distance.ln() - prev_dist.ln()) / dt;
            target_beta = (log_rate * SYSTEM_LOG_ZOOM_SENSITIVITY).clamp(-MAX_BETA, MAX_BETA);
        }
        tracker.prev_system_distance = Some(distance);
        tracker.prev_camera_pos = Some(camera_transform.translation);
        tracker.prev_transition_progress = None;
    }
    tracker.prev_interstellar = Some(is_interstellar);

    // Smooth with snappy attack when zooming and silky exponential decay when stopping.
    let rate = if target_beta.abs() > tracker.smoothed_beta.abs() {
        ATTACK_RATE_PER_SECOND
    } else {
        RELEASE_RATE_PER_SECOND
    };
    let alpha = 1.0 - (-rate * dt).exp();
    tracker.smoothed_beta += (target_beta - tracker.smoothed_beta) * alpha;
    if tracker.smoothed_beta.abs() < 0.0015 && target_beta.abs() < 0.0015 {
        tracker.smoothed_beta = 0.0;
    }

    telemetry.beta = tracker.smoothed_beta;
    settings.params = Vec4::new(tracker.smoothed_beta, aspect, CHROMA_STRENGTH, DOPPLER_GAIN);
}
