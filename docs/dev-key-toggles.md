# Development keyboard controls

This is the current keyboard map for the stellar-system sandbox. Each binding is triggered once when its key is pressed; holding a key does not repeat the action. These scene controls are handled by the normal input path. The optional `dev-control` feature separately enables the loopback HTTP interface described in [command-control](command-control.md).

| Key | Effect | Conditions and details |
|---|---|---|
| `Escape` | Clear the selection in overview, or return to overview from another navigation mode. | Context-dependent navigation action. |
| `S` | Cycle the active visual scale mode: `Adaptive` -> `Presentation` -> `Physical` -> `Adaptive`. | While focused on a minor moon, the selected mode applies immediately and the camera smoothly retargets the moon. |
| `U` | Toggle selection and orbit indicators. | Shows or hides the scene UI overlays. |
| `I` | Aim the camera at the next star or major planet. | Cycles outward by orbit extent, then wraps to the first body. Minor moons are skipped; this changes the camera aim rather than selecting/focusing the body. |
| `T` | Cycle simulation speed through `1`, `3`, `60`, `3,600`, `21,600`, `43,200`, `86,400`, and `604,800` simulated seconds per real second. | These are 1 second, 3 seconds, 1 minute, 1 hour, 6 hours, 12 hours, 1 day, and 1 week per real second. This changes the selected rate without unpausing a paused clock. |
| `W` | Cycle the gas-giant cloud wind multiplier through `1`, `1.25`, `1.5`, `2`, `2.5`, `3`, `4`, `6`, `8`, `10`, `20`, `50`, `100`, `250`, `500`, and `1,000`. | Adjusts cloud animation speed while preserving its current phase at the time of the change. |
| `F8` | Cycle ring-wake diagnostic views: `off` -> `flow` -> `jacobian` -> `inverse_residual` -> `off`. | `flow` visualizes the forward displacement field; `jacobian` shows local site-map expansion, compression, or folding; `inverse_residual` shows the normalized residual from the inverse search. |
| `J` | Replace the focused minor moon's procedural shape and surface appearance with a new seeded variant. | Only applies when a minor moon is fully focused. Other bodies and their records are unchanged. |
| `Space` | Pause or resume the simulation. | Preserves the selected simulation speed. |

The keyboard bindings are registered in [`input.rs`](../src/presentation/scene/input.rs). Their action effects are applied in [`action_application.rs`](../src/presentation/scene/action_application.rs); cloud-speed cycling and ring-wake diagnostic modes are defined in the corresponding scene modules. The `game.describe` response also lists these shortcuts.
