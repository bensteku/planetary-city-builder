# Development keyboard controls

This is the current keyboard map for the M2 sandbox. Each binding is triggered once when its key is pressed; holding a key does not repeat the action. These controls are handled by the normal input path. The optional `dev-control` feature separately enables the loopback HTTP interface indexed in [command-control](command-control.md); action behavior is documented in its focused references.

| Key | Effect | Conditions and details |
|---|---|---|
| `R` | Generate a complete new stellar system using the default generation config and a fresh operating-system-random seed. | Triggers once on key press from any navigation mode. Generation and scene replacement run synchronously, so the window may stop responding until they finish. A successful replacement clears selection, returns the camera to overview, and preserves sandbox time and simulation speed. |
| `G` | Rebuild the global universe from a fresh operating-system-random world seed and the currently installed global settings. | Triggers once on key press. Rebuilds the catalog, starfield and active system through `rebuild_global_universe`; generation and scene replacement run synchronously, so the window may stop responding until they finish. |
| `M` | Animate between the system and interstellar presentation views. | Triggers once on key press and submits `set_view_mode` with `transition_policy: animated`. Entering system view uses the active lock or manual selection; otherwise it targets the nearest projected marker. Pressing M during travel reverses toward the other endpoint. Wheel input can take over at the current progress. The active system and simulation time are preserved on return. |
| `Escape` | Clear the selection in overview, or return to overview from another navigation mode. | Context-dependent navigation action. |
| `S` | Cycle the active visual scale mode: `Adaptive` -> `Presentation` -> `Physical` -> `Adaptive`. | While focused on a minor moon, the selected mode applies immediately and the camera smoothly retargets the moon. |
| `U` | Cycle the selection and orbit indicators through all indicators, without minor-moon orbits, then hidden. | The game starts without minor-moon orbit indicators. The middle mode retains selection and all other body and frame orbit indicators. |
| `H` | Toggle the potential-habitability overlay. | Its enabled state and visibility are independent of U and camera focus; it draws while its screen data is current. |
| `I` | Aim the camera at the next star or major planet. | Cycles outward by orbit extent, then wraps to the first body. Minor moons are skipped; this changes the camera aim rather than selecting/focusing the body. |
| `T` | Cycle simulation speed through `1`, `3`, `60`, `3,600`, `21,600`, `43,200`, `86,400`, and `604,800` simulated seconds per real second. | These are 1 second, 3 seconds, 1 minute, 1 hour, 6 hours, 12 hours, 1 day, and 1 week per real second. This changes the selected rate without unpausing a paused clock. |
| `J` | Replace the focused minor moon's procedural shape and surface appearance with a new seeded variant. | Only applies when a minor moon is fully focused. Other bodies and their records are unchanged. |
| `Space` | Pause or resume the simulation. | Preserves the selected simulation speed. |

The keyboard bindings are registered in [`input.rs`](../src/presentation/scene/input.rs). Their action effects are applied in [`action_application.rs`](../src/presentation/scene/action_application.rs). The cloud-wind multiplier remains available through the shared `cycle_cloud_wind_speed_multiplier` game action, but it no longer has a keyboard binding. The `game.describe` response also lists the current shortcuts.
