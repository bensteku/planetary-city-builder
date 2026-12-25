# Pre-M1.4 — Shared scene commands and HTTP control

**Status:** Implementation complete; live API and command-runner smoke checks passed. Camera visual acceptance remains deferred to the camera-debugging work.

## Decisions

- Player-facing navigation, display-scale and sandbox-clock changes use a serializable `GameAction` enum. Mouse/keyboard controls, individual HTTP commands and scenario steps submit those same actions to one ordered queue and executor.
- The initial action schema is version 1. Body targets use their stable string `BodyId` (`system-N/star`, `system-N/planet-N`, or `system-N/planet-N/moon-N`), not Bevy entity IDs.
- Live control uses Bevy Remote Protocol's HTTP transport only when built with `dev-control` and started using `--control-http`. It binds to `127.0.0.1:15702`.
- Bevy's default BRP ECS read/write methods are removed from the main method registry before the HTTP listener starts. The render-world BRP method registry is empty. The game surface exposes `game.describe`, `game.action`, `game.run_scenario`, `game.command_status`, `game.inspect` and `game.capture`.
- The action queue is bounded at 256 commands and processes at most 32 actions per update. A scenario can contain up to 128 steps and place a bounded frame wait before each action. Command status is retained for the most recent 256 remote requests.
- `game.inspect` reports camera pose, selection, scale blend, viewport, sandbox clock and display-space body state. `game.capture` only accepts a flat PNG filename and writes under `captures/`.
- Space pauses/resumes sandbox time. HTTP and scenario actions can explicitly set elapsed simulation time, pause or resume. Camera transitions continue on real time while orbital movement is paused.
- Scenario files are data, not a new scripting language. The included PowerShell runner submits a scenario through the live API, polls its per-step results, and requests a screenshot. This first visual runner still needs the normal rendered app; headless scenario execution is future work.

## Risks and limits

- Bevy Remote Protocol opens a separate render-side listener as well as the main listener when rendering is enabled. Both use loopback defaults; the render registry is cleared and has no game methods.
- The HTTP server and scenario runner are development tools, not a product/network security boundary. Do not bind the server to a public interface.
- Frame waits are update counts, so they are deterministic in action order but not in wall-clock duration. A future scenario format may need explicit state conditions for transition completion.
- Screenshot capture is asynchronous. The API acknowledges scheduling; the runner waits for a nonzero PNG file whose size has stabilized.
- The sample scenario avoids panning. A live scenario that included a pan produced a black-space view; the owner identified the pan/camera behavior as still broken and deferred its debugging. This API milestone does not claim that camera behavior is visually correct.

## Files

- `src/presentation/actions.rs` — versioned actions, bounded queue and scenario step scheduling.
- `src/presentation/remote.rs` — restricted BRP methods, inspection and screenshot capture.
- `docs/command-control.md` — compact API index; current action details live under `docs/command-control/actions/`.
- `scenarios/navigation-smoke.json` and `scripts/run-scene-scenario.ps1` — runnable visual scenario.
