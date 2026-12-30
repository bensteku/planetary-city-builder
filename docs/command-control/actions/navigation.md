# Navigation actions

This page covers `orbit_camera`, `pan_camera`, `zoom_camera`, `focus_body`, `look_at_body`, `cycle_major_body_look_target`, `return_to_overview`, `clear_selection`, `toggle_ui_overlays`, `cycle_scale_mode`, `set_scale_mode`, `set_view_mode`, `select_system` and `clear_system_selection`. Their JSON fields are listed in the [command API index](../../command-control.md).

## Camera and focus

- `orbit_camera` and `pan_camera` take a two-component `delta_physical_px`. Each component must be finite and have magnitude at most 100,000 physical pixels. In either presentation view, left-button drag orbits and right-button drag pans through these same typed actions.
- `zoom_camera` takes finite `wheel_steps` with magnitude at most 1,000. Positive steps zoom in; negative steps zoom out. The mouse wheel submits this action in both views.
- `focus_body` takes a stable `body_id` in the current scene. A missing body is rejected. Focusing starts a camera transition; a completed command result means the transition was started, not that it has finished.
- `look_at_body` rotates the camera toward the body while preserving its position and zoom distance. It does not change selection.
- `cycle_major_body_look_target` aims at stars, planets and major moons in order of system extent, then wraps. It skips minor moons.
- `return_to_overview` returns to the saved overview pose. `clear_selection` clears selection without changing the current view.

## Scale and overlays

`cycle_scale_mode` advances through `adaptive`, `presentation` and `physical`. `set_scale_mode` selects one directly. Changing the mode while a minor moon is focused applies the mode and retargets the camera smoothly; focusing a minor moon by itself preserves the current mode.

`set_view_mode` accepts `system` or `interstellar` and is idempotent. Switching from system to interstellar preserves the active system and simulation time. Switching back while a generated system is selected installs that catalog record as the active system, updates the system's starfield localization and resets system navigation to its overview; with no selection it returns to the current system. The handoff is immediate and preserves simulation time. The system world and interstellar marker layers are exclusive; only the shared starfield background is drawn in both views. System orbit and habitability overlays stay on the system overlay pass, while the selected interstellar marker ring uses a separate overlay pass. `game.inspect.navigation.presentation_view_mode` reports the active presentation view. The interstellar view starts at a catalog-fitted pose; its left-drag orbit, right-drag pan and wheel zoom use the shared camera actions. The pose remains when switching away and back, and a catalog rebuild refits it. `game.markers` reports target, yaw, pitch and distance in the interstellar view frame. M2.4 adds continuous transitions, target locking and screen-space continuity. The `M` keyboard binding submits this action for the other view mode.

`select_system` takes a numeric stable `system_id` from the generated global catalog. It succeeds only when that ID has a derived marker and the interstellar view is active; it changes the selected system identity without immediately replacing the active scene. Pointer clicks on generated markers submit this action and display the selected system's yellow UI-layer ring. Overlapping markers resolve by nearest projected center, then stable `SystemId`, then `BodyId`. Clicking empty space submits `clear_system_selection`; the clear action is idempotent and can also be used from a scenario or `game.action`. Selection is reported by [`game.markers`](../interstellar-markers.md). When `set_view_mode: system` follows a selection, the selected catalog record becomes active. Selection remains available when returning to interstellar view until cleared or removed by a catalog rebuild.

`toggle_ui_overlays` cycles through `all_indicators`, `without_minor_moon_orbits` and `hidden`. The first mode shows selection and every body and frame orbit indicator. The second keeps the selection indicator and all other orbit indicators, while hiding only `MinorMoon` body orbits. The third hides selection and orbit indicators. The game starts in `without_minor_moon_orbits`. This action does not hide body presentation cues such as unresolved-body markers or the independently controlled habitability overlay. `game.inspect` returns the current `ui_overlay_mode`; its existing `ui_overlays_visible` field remains true for the first two modes and false for `hidden`.

Keyboard bindings that submit these actions are listed in the [development key toggles reference](../../dev-key-toggles.md).
