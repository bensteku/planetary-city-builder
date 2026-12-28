# Navigation actions

This page covers `orbit_camera`, `pan_camera`, `zoom_camera`, `focus_body`, `look_at_body`, `cycle_major_body_look_target`, `return_to_overview`, `clear_selection`, `toggle_ui_overlays`, `cycle_scale_mode` and `set_scale_mode`. Their JSON fields are listed in the [command API index](../../command-control.md).

## Camera and focus

- `orbit_camera` and `pan_camera` take a two-component `delta_physical_px`. Each component must be finite and have magnitude at most 100,000 physical pixels.
- `zoom_camera` takes finite `wheel_steps` with magnitude at most 1,000. Positive steps zoom in; negative steps zoom out.
- `focus_body` takes a stable `body_id` in the current scene. A missing body is rejected. Focusing starts a camera transition; a completed command result means the transition was started, not that it has finished.
- `look_at_body` rotates the camera toward the body while preserving its position and zoom distance. It does not change selection.
- `cycle_major_body_look_target` aims at stars, planets and major moons in order of system extent, then wraps. It skips minor moons.
- `return_to_overview` returns to the saved overview pose. `clear_selection` clears selection without changing the current view.

## Scale and overlays

`cycle_scale_mode` advances through `adaptive`, `presentation` and `physical`. `set_scale_mode` selects one directly. Changing the mode while a minor moon is focused applies the mode and retargets the camera smoothly; focusing a minor moon by itself preserves the current mode.

`toggle_ui_overlays` cycles through `all_indicators`, `without_minor_moon_orbits` and `hidden`. The first mode shows selection and every body and frame orbit indicator. The second keeps the selection indicator and all other orbit indicators, while hiding only `MinorMoon` body orbits. The third hides selection and orbit indicators. The game starts in `without_minor_moon_orbits`. This action does not hide body presentation cues such as unresolved-body markers or the independently controlled habitability overlay. `game.inspect` returns the current `ui_overlay_mode`; its existing `ui_overlays_visible` field remains true for the first two modes and false for `hidden`.

Keyboard bindings that submit these actions are listed in the [development key toggles reference](../../dev-key-toggles.md).
