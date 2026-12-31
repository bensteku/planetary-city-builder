use super::InterstellarViewState;
use crate::{
    presentation::{
        actions::PresentationViewMode,
        scene::{starfield_view::StarfieldViewConfig, transition_blend::camera_pullback_progress},
    },
    starfield::{StarfieldPositionM, StarfieldRotation, StarfieldViewInput},
};

pub(super) struct StarfieldCameraPath {
    source_view: StarfieldViewConfig,
    start_observer_m: StarfieldPositionM,
    target_view: StarfieldViewInput,
}

impl InterstellarViewState {
    pub(in crate::presentation::scene) fn system_starfield_cue_progress(&self) -> Option<f32> {
        (self.mode == PresentationViewMode::System).then(|| {
            camera_pullback_progress(
                self.system_lock
                    .map_or(1.0, |lock| lock.approach_progress)
                    .clamp(0.0, 1.0),
            )
        })
    }

    pub(in crate::presentation::scene) fn begin_starfield_camera_path(
        &mut self,
        source_view: StarfieldViewConfig,
        target_view: StarfieldViewInput,
    ) {
        self.starfield_transition = Some(StarfieldCameraPath {
            start_observer_m: source_view.view_input().observer_position_m,
            source_view,
            target_view,
        });
    }

    pub(in crate::presentation::scene) fn transition_source_starfield(
        &self,
    ) -> Option<&StarfieldViewConfig> {
        self.starfield_transition
            .as_ref()
            .map(|path| &path.source_view)
    }

    pub(in crate::presentation::scene) fn transition_starfield_view_input(
        &self,
        active_view_input: StarfieldViewInput,
    ) -> StarfieldViewInput {
        let Some(path) = self.starfield_transition.as_ref() else {
            if self.mode == PresentationViewMode::Interstellar {
                // System-local orientation cannot rotate the Milky Way plane or distant
                // starfield sources away from the fixed Galactic camera frame.
                return StarfieldViewInput {
                    system_to_starfield_rotation: StarfieldRotation::IDENTITY,
                    ..active_view_input
                };
            }
            return active_view_input;
        };
        if self.mode == PresentationViewMode::Interstellar {
            return path.source_view.view_input();
        }
        let progress = self
            .system_lock
            .map_or(1.0, |lock| lock.approach_progress.clamp(0.0, 1.0));
        let progress = camera_pullback_progress(progress);
        let amount = progress * progress * (3.0 - 2.0 * progress);
        let start = path.start_observer_m;
        let target = path.target_view.observer_position_m;
        StarfieldViewInput {
            observer_position_m: StarfieldPositionM::new(
                start.x_m + (target.x_m - start.x_m) * f64::from(amount),
                start.y_m + (target.y_m - start.y_m) * f64::from(amount),
                start.z_m + (target.z_m - start.z_m) * f64::from(amount),
            ),
            system_to_starfield_rotation: path.target_view.system_to_starfield_rotation,
        }
    }

    pub(in crate::presentation::scene) fn finish_starfield_camera_path(
        &mut self,
    ) -> Option<StarfieldViewConfig> {
        self.starfield_transition
            .take()
            .map(|path| path.source_view)
    }
}
