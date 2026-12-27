use bevy::prelude::Resource;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use super::generation::{assess_habitability_planets, rebuild_habitability_screen};
use super::model::{BodyRecord, HabitabilityScreen, OrbitalFrameRecord, ResolvedGenerationConfig};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HabitabilityScreenFreshness {
    Current,
    Recomputing,
    Failed,
}

impl HabitabilityScreenFreshness {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Recomputing => "recomputing",
            Self::Failed => "failed",
        }
    }
}

/// Runtime-owned screen data. Systems that only consume the map receive it through `Res`.
#[derive(Resource)]
pub struct HabitabilityScreenRuntime {
    screen: Arc<HabitabilityScreen>,
    freshness: HabitabilityScreenFreshness,
    failure: Option<String>,
    revision: u64,
    grid_revision: u64,
    in_flight_revision: Option<u64>,
    in_flight_full_rebuild: bool,
    pending: Option<RebuildJob>,
    worker: Option<ScreenWorker>,
}

impl HabitabilityScreenRuntime {
    pub fn new(screen: HabitabilityScreen) -> Self {
        Self {
            screen: Arc::new(screen),
            freshness: HabitabilityScreenFreshness::Current,
            failure: None,
            revision: 0,
            grid_revision: 0,
            in_flight_revision: None,
            in_flight_full_rebuild: false,
            pending: None,
            worker: None,
        }
    }

    pub fn screen(&self) -> &HabitabilityScreen {
        self.screen.as_ref()
    }

    pub const fn freshness(&self) -> HabitabilityScreenFreshness {
        self.freshness
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Advances only when family grid cells are replaced, not when planet assessments refresh.
    pub const fn grid_revision(&self) -> u64 {
        self.grid_revision
    }

    pub(crate) fn replace(&mut self, screen: HabitabilityScreen) {
        self.advance_revision();
        self.grid_revision = self.grid_revision.wrapping_add(1);
        self.pending = None;
        self.screen = Arc::new(screen);
        self.freshness = HabitabilityScreenFreshness::Current;
        self.failure = None;
    }

    pub(crate) fn request_full_rebuild(
        &mut self,
        stars: Vec<BodyRecord>,
        planets: Vec<BodyRecord>,
        frames: Vec<OrbitalFrameRecord>,
        settings: ResolvedGenerationConfig,
    ) {
        let revision = self.advance_revision();
        self.pending = Some(RebuildJob {
            revision,
            stars,
            planets,
            frames,
            settings,
            mode: RebuildMode::Full,
        });
        self.mark_recomputing();
        self.dispatch_pending();
    }

    pub(crate) fn request_planet_assessment_refresh(
        &mut self,
        stars: Vec<BodyRecord>,
        planets: Vec<BodyRecord>,
        frames: Vec<OrbitalFrameRecord>,
        settings: ResolvedGenerationConfig,
    ) {
        let revision = self.advance_revision();
        let grid_rebuild_is_pending = self.in_flight_full_rebuild
            || self
                .pending
                .as_ref()
                .is_some_and(|job| matches!(&job.mode, RebuildMode::Full));
        let mode = if grid_rebuild_is_pending {
            RebuildMode::Full
        } else {
            RebuildMode::PlanetAssessments(Arc::clone(&self.screen))
        };
        self.pending = Some(RebuildJob {
            revision,
            stars,
            planets,
            frames,
            settings,
            mode,
        });
        self.mark_recomputing();
        self.dispatch_pending();
    }

    pub(crate) fn poll_rebuild(&mut self) -> bool {
        let mut changed = false;
        if self.in_flight_revision.is_none() {
            return self.dispatch_pending();
        }
        let result = self.worker.as_ref().map(ScreenWorker::try_receive);
        match result {
            Some(Ok(Some(result))) => {
                self.in_flight_revision = None;
                self.in_flight_full_rebuild = false;
                if result.revision == self.revision {
                    match result.screen {
                        Ok(RebuildOutput::Full(screen)) => {
                            self.screen = Arc::new(screen);
                            self.grid_revision = self.grid_revision.wrapping_add(1);
                            self.freshness = HabitabilityScreenFreshness::Current;
                            self.failure = None;
                            changed = true;
                        }
                        Ok(RebuildOutput::PlanetAssessments(assessments)) => {
                            Arc::make_mut(&mut self.screen).planet_assessments = assessments;
                            self.freshness = HabitabilityScreenFreshness::Current;
                            self.failure = None;
                            changed = true;
                        }
                        Err(error) => {
                            self.mark_failed(error);
                            changed = true;
                        }
                    }
                }
            }
            Some(Ok(None)) | None => {}
            Some(Err(error)) => {
                let failed_revision = self.in_flight_revision.take();
                self.worker = None;
                self.in_flight_full_rebuild = false;
                if failed_revision == Some(self.revision) && self.pending.is_none() {
                    self.mark_failed(error);
                    changed = true;
                }
            }
        }
        self.dispatch_pending() || changed
    }

    fn advance_revision(&mut self) -> u64 {
        self.revision = self.revision.wrapping_add(1);
        self.revision
    }

    fn mark_recomputing(&mut self) {
        self.freshness = HabitabilityScreenFreshness::Recomputing;
        self.failure = None;
    }

    fn mark_failed(&mut self, error: String) {
        self.freshness = HabitabilityScreenFreshness::Failed;
        self.failure = Some(error);
    }

    fn dispatch_pending(&mut self) -> bool {
        if self.in_flight_revision.is_some() || self.pending.is_none() {
            return false;
        }
        if self.worker.is_none() {
            match ScreenWorker::spawn() {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => {
                    self.pending = None;
                    self.mark_failed(error);
                    return true;
                }
            }
        }

        let job = self.pending.take().expect("pending rebuild was checked");
        let revision = job.revision;
        let full_rebuild = matches!(&job.mode, RebuildMode::Full);
        let Some(worker) = &self.worker else {
            self.mark_failed("habitability screen worker is unavailable".to_owned());
            return true;
        };
        if let Err(error) = worker.send(job) {
            self.worker = None;
            self.mark_failed(error);
            return true;
        }
        self.in_flight_revision = Some(revision);
        self.in_flight_full_rebuild = full_rebuild;
        false
    }
}

struct RebuildJob {
    revision: u64,
    stars: Vec<BodyRecord>,
    planets: Vec<BodyRecord>,
    frames: Vec<OrbitalFrameRecord>,
    settings: ResolvedGenerationConfig,
    mode: RebuildMode,
}

enum RebuildMode {
    Full,
    PlanetAssessments(Arc<HabitabilityScreen>),
}

struct RebuildResult {
    revision: u64,
    screen: Result<RebuildOutput, String>,
}

enum RebuildOutput {
    Full(HabitabilityScreen),
    PlanetAssessments(Vec<super::model::PlanetHabitabilityAssessment>),
}

enum WorkerMessage {
    Rebuild(Box<RebuildJob>),
    Shutdown,
}

struct ScreenWorker {
    jobs: mpsc::Sender<WorkerMessage>,
    results: Mutex<mpsc::Receiver<RebuildResult>>,
}

impl ScreenWorker {
    fn spawn() -> Result<Self, String> {
        let (job_sender, job_receiver) = mpsc::channel();
        let (result_sender, result_receiver) = mpsc::channel();
        thread::Builder::new()
            .name("habitability-screen-rebuild".to_owned())
            .spawn(move || {
                while let Ok(message) = job_receiver.recv() {
                    let WorkerMessage::Rebuild(job) = message else {
                        break;
                    };
                    let result = rebuild(*job);
                    if result_sender.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("could not start habitability screen worker: {error}"))?;
        Ok(Self {
            jobs: job_sender,
            results: Mutex::new(result_receiver),
        })
    }

    fn send(&self, job: RebuildJob) -> Result<(), String> {
        self.jobs
            .send(WorkerMessage::Rebuild(Box::new(job)))
            .map_err(|_| "habitability screen worker stopped".to_owned())
    }

    fn try_receive(&self) -> Result<Option<RebuildResult>, String> {
        let receiver = self
            .results
            .lock()
            .map_err(|_| "habitability screen result lock is poisoned".to_owned())?;
        match receiver.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err("habitability screen worker stopped before returning a result".to_owned())
            }
        }
    }
}

impl Drop for ScreenWorker {
    fn drop(&mut self) {
        let _ = self.jobs.send(WorkerMessage::Shutdown);
    }
}

fn rebuild(job: RebuildJob) -> RebuildResult {
    let screen = match job.mode {
        RebuildMode::Full => {
            rebuild_habitability_screen(&job.stars, &job.planets, &job.frames, &job.settings)
                .map(RebuildOutput::Full)
                .map_err(|error| error.to_string())
        }
        RebuildMode::PlanetAssessments(screen) => {
            assess_habitability_planets(&job.stars, &job.planets, &screen, &job.settings)
                .map(RebuildOutput::PlanetAssessments)
                .map_err(|error| error.to_string())
        }
    };
    RebuildResult {
        revision: job.revision,
        screen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{
        BodyKind, CountRange, GenerationConfig, GenerationOverrides, HabitabilityScreenSettings,
        SystemId, generate_system,
    };
    use std::{thread, time::Duration};

    fn test_system() -> super::super::model::GeneratedSystem {
        let config = GenerationConfig {
            overrides: GenerationOverrides {
                planet_count: Some(CountRange::new(1, 1)),
                ..GenerationOverrides::default()
            },
            habitability_screen: HabitabilityScreenSettings {
                cells_per_side: 8,
                stellar_phase_samples: 4,
                ..HabitabilityScreenSettings::default()
            },
            ..GenerationConfig::default()
        };
        generate_system(SystemId(71), 42, &config).expect("small test system")
    }

    fn wait_until_current(runtime: &mut HabitabilityScreenRuntime) {
        for _ in 0..2_000 {
            runtime.poll_rebuild();
            if runtime.freshness() != HabitabilityScreenFreshness::Recomputing {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
        panic!("habitability screen rebuild did not finish in time");
    }

    #[test]
    fn edit_rebuild_replaces_screen_only_after_worker_finishes() {
        let system = test_system();
        let mut stars: Vec<_> = system
            .bodies
            .iter()
            .filter(|body| body.kind.is_system_center())
            .cloned()
            .collect();
        let planets: Vec<_> = system
            .bodies
            .iter()
            .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
            .cloned()
            .collect();
        let old_screen = system.habitability_screen.clone();
        let mut runtime = HabitabilityScreenRuntime::new(old_screen.clone());
        stars[0].luminosity_w = Some(stars[0].luminosity_w.unwrap() * 2.0);
        runtime.request_full_rebuild(
            stars,
            planets,
            system.frames.clone(),
            system.resolved_config.clone(),
        );

        assert_eq!(
            runtime.freshness(),
            HabitabilityScreenFreshness::Recomputing
        );
        assert_eq!(runtime.screen(), &old_screen);
        wait_until_current(&mut runtime);
        assert_eq!(runtime.freshness(), HabitabilityScreenFreshness::Current);
        assert_ne!(runtime.screen(), &old_screen);
    }

    #[test]
    fn regeneration_replacement_advances_grid_revision_and_clears_staleness() {
        let system = test_system();
        let mut runtime = HabitabilityScreenRuntime::new(system.habitability_screen.clone());
        let initial_revision = runtime.grid_revision();
        let mut replacement = system.habitability_screen;
        replacement.settings.min_mean_flux_earth = 0.3;

        runtime.replace(replacement.clone());

        assert_eq!(runtime.grid_revision(), initial_revision.wrapping_add(1));
        assert_eq!(runtime.freshness(), HabitabilityScreenFreshness::Current);
        assert_eq!(runtime.screen(), &replacement);
        assert_eq!(runtime.failure(), None);
    }

    #[test]
    fn latest_assessment_refresh_wins_when_edits_arrive_during_rebuild() {
        let system = test_system();
        let stars: Vec<_> = system
            .bodies
            .iter()
            .filter(|body| body.kind.is_system_center())
            .cloned()
            .collect();
        let mut planets: Vec<_> = system
            .bodies
            .iter()
            .filter(|body| matches!(body.kind, BodyKind::RockyPlanet | BodyKind::GasGiant))
            .cloned()
            .collect();
        let mut runtime = HabitabilityScreenRuntime::new(system.habitability_screen.clone());
        runtime.request_full_rebuild(
            stars.clone(),
            planets.clone(),
            system.frames.clone(),
            system.resolved_config.clone(),
        );
        let mut orbit = planets[0].orbit.unwrap();
        orbit.semi_major_axis_m = 1.0e14;
        planets[0].orbit = Some(orbit);
        runtime.request_planet_assessment_refresh(
            stars,
            planets,
            system.frames.clone(),
            system.resolved_config.clone(),
        );
        wait_until_current(&mut runtime);

        assert_eq!(runtime.screen().planet_assessments.len(), 1);
        assert!(!runtime.screen().planet_assessments[0].stable_family_orbit);
        assert_eq!(
            runtime.screen().planet_assessments[0].orbit_flux_coverage,
            None
        );
    }
}
