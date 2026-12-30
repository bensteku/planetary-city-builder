use super::{
    interstellar_view::InterstellarViewState,
    starfield_view::StarfieldViewConfig,
    state::{PendingReplacement, PreparedSystemHandoff, PreparedSystemScene},
};
use crate::presentation::{actions::GameAction, actions::PresentationViewMode};
use crate::universe::{GeneratedSystemMetadata, GlobalUniverse, SystemId};

pub(super) fn prepare_locked_system_handoff(
    view_state: &mut InterstellarViewState,
    active_system: &GeneratedSystemMetadata,
    universe: Option<&GlobalUniverse>,
    starfield_view: Option<&StarfieldViewConfig>,
) -> Result<(), String> {
    let Some(lock) = view_state.system_lock() else {
        return Ok(());
    };
    if view_state.prepared_system_handoff(lock.system_id).is_some() {
        return Ok(());
    }
    let universe = universe.ok_or_else(|| "global universe state is not installed".to_owned())?;
    let handoff =
        prepare_system_handoff(lock.system_id, active_system.id, universe, starfield_view)?;
    if view_state.cache_prepared_system_handoff(handoff) {
        Ok(())
    } else {
        Err("locked target changed while its system presentation was prepared".to_owned())
    }
}

pub(super) fn prepare_system_view_mode(
    action: GameAction,
    progressive: bool,
    request_id: Option<String>,
    view_state: &mut InterstellarViewState,
    active_system: &GeneratedSystemMetadata,
    universe: Option<&GlobalUniverse>,
    starfield_view: Option<&mut StarfieldViewConfig>,
) -> Result<Option<PendingReplacement>, String> {
    let locked_target = view_state.system_lock();
    let Some(target_id) = locked_target
        .map(|lock| lock.system_id)
        .or_else(|| view_state.selected_system_id())
    else {
        view_state.set_mode(PresentationViewMode::System);
        return Ok(None);
    };

    let handoff = if let Some(lock) = locked_target {
        if view_state.prepared_system_handoff(target_id).is_none()
            && let Err(error) = prepare_locked_system_handoff(
                view_state,
                active_system,
                universe,
                starfield_view.as_deref(),
            )
        {
            view_state.rollback_prepared_system_handoff(lock.system_id);
            return Err(error);
        }
        view_state
            .take_prepared_system_handoff(target_id)
            .ok_or_else(|| {
                format!(
                    "locked target system {} is not prepared for handoff",
                    target_id.0
                )
            })?
    } else {
        let universe =
            universe.ok_or_else(|| "global universe state is not installed".to_owned())?;
        prepare_system_handoff(
            target_id,
            active_system.id,
            universe,
            starfield_view.as_deref(),
        )?
    };

    match handoff.scene {
        PreparedSystemScene::AlreadyActive {
            starfield_view_config,
        } => {
            let Some(active_starfield_view) = starfield_view else {
                return Err("starfield view configuration is not installed".to_owned());
            };
            if progressive {
                let source_view = active_starfield_view.clone();
                let target_view = starfield_view_config.view_input();
                *active_starfield_view = starfield_view_config;
                view_state.begin_starfield_camera_path(source_view, target_view);
            } else {
                *active_starfield_view = starfield_view_config;
            }
            view_state.complete_prepared_system_handoff(target_id, progressive);
            Ok(None)
        }
        PreparedSystemScene::Replacement {
            system,
            starfield_view_config,
        } => {
            #[cfg(not(feature = "dev-control"))]
            let _ = request_id;
            Ok(Some(PendingReplacement {
                system,
                action,
                global_universe: None,
                starfield_view_config: Some(starfield_view_config),
                progressive_system_handoff: progressive,
                #[cfg(feature = "dev-control")]
                request_id,
            }))
        }
    }
}

fn prepare_system_handoff(
    target_system_id: SystemId,
    active_system_id: SystemId,
    universe: &GlobalUniverse,
    current_starfield_view: Option<&StarfieldViewConfig>,
) -> Result<PreparedSystemHandoff, String> {
    let record = universe.system(target_system_id).ok_or_else(|| {
        format!(
            "selected system {} is absent from the global catalog",
            target_system_id.0
        )
    })?;
    let mut starfield_view = current_starfield_view
        .cloned()
        .ok_or_else(|| "starfield view configuration is not installed".to_owned())?;
    starfield_view
        .set_view_input(record.localization().starfield_view_input())
        .map_err(|error| format!("selected system starfield view failed: {error}"))?;

    if target_system_id == active_system_id {
        return Ok(PreparedSystemHandoff {
            system_id: target_system_id,
            scene: PreparedSystemScene::AlreadyActive {
                starfield_view_config: starfield_view,
            },
        });
    }

    Ok(PreparedSystemHandoff {
        system_id: target_system_id,
        scene: PreparedSystemScene::Replacement {
            system: record.system().clone(),
            starfield_view_config: starfield_view,
        },
    })
}
