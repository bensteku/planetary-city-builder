# Scene command and scenario API

The development HTTP surface is opt-in. Build and run it from the repository root:

```powershell
cargo run --features dev-control -- --control-http
```

The main API listens on `127.0.0.1:15702`. It uses Bevy Remote Protocol's JSON-RPC 2.0 request envelope. The server registers only the `game.*` methods described below; Bevy's generic ECS read and mutation methods are removed before the HTTP transport starts. The HTTP feature is disabled in ordinary runs.

Each request uses this shape:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "game.action",
  "params": {}
}
```

The `params` and result payloads use schema version `1`. `game.describe` returns the current method and action names. `game.inspect` is read-only and returns camera/navigation state, the actual ECS camera position/quaternion/forward/up vectors, display scaling, simulation clock state, ambient light color and brightness, queued command count, and current body IDs with display-space positions and radii.

## Actions

Submit one action with `game.action`:

```json
{
  "schema_version": 1,
  "request_id": "focus-earth-01",
  "action": {"type": "focus_body", "body_id": "system-1/planet-0"}
}
```

Supported action types are:

- `orbit_camera`: `delta_physical_px: [x, y]`
- `pan_camera`: `delta_physical_px: [x, y]`
- `zoom_camera`: `wheel_steps: number`
- `focus_body`: stable `body_id` string such as `system-1/planet-0/moon-0`
- `return_to_overview`
- `clear_selection`
- `cycle_scale_mode`
- `set_scale_mode`: `mode` is `adaptive`, `presentation`, or `physical`
- `pause_time`
- `resume_time`
- `set_simulation_time`: `elapsed_seconds` is a finite, nonnegative sandbox time in seconds; use this before pausing to reproduce an orbital phase.
- `set_ambient_light`: `color_srgb` has three finite components in `0..=1`; `brightness` is finite in `0..=10000`.

For example, set a subdued cool fill without changing the solar light:

```json
{
  "schema_version": 1,
  "request_id": "set-night-fill-01",
  "action": {
    "type": "set_ambient_light",
    "color_srgb": [0.20, 0.25, 0.36],
    "brightness": 0.8
  }
}
```

The action is validated, queued, then applied by the same executor used by mouse and keyboard controls. `completed` means the action was applied; camera focus transitions can continue afterward. Receipts start with `status: "queued"`; poll `game.command_status` for completion or rejection:

Focusing a moon frames the moon and its parent together, using the current orbital position and camera viewport. The moon remains the camera anchor while it moves.

```json
{"schema_version": 1, "request_id": "focus-earth-01"}
```

For scenario polling, `request_ids` accepts up to 128 IDs and returns a result for each:

```json
{"schema_version": 1, "request_ids": ["nav-smoke/step-0", "nav-smoke/step-1"]}
```

The queue and status history are bounded. A full queue or recently reused request ID is rejected. IDs can be reused after their result ages out of the retained history.

## Scenario files

`game.run_scenario` accepts a JSON file containing an ordered action list. Each step can wait a bounded number of rendered update frames before enqueueing its action. Commands then flow through the same action queue and executor as live requests and normal controls.

Run the included example and save a screenshot:

```powershell
.
scripts\run-scene-scenario.ps1 -ScenarioPath scenarios\navigation-smoke.json
```

The runner assigns a unique scenario ID and waits for every action result. Before requesting a PNG, it also waits up to five seconds for any camera focus/return transition to finish, reports the actual camera position and rotation alongside its target and the selected body's display-space position, and checks whether that body is in front of the camera. This distinguishes a camera pose that points away from the scene from a rendering issue, and avoids inspecting a focus transition as though it were the final pose. The example pauses the simulation and resets elapsed time to zero, so its orbital phase is reproducible across runs. `wait_frames_before` is useful for letting camera focus transitions finish before the next action. It counts app updates, so its elapsed wall time depends on frame rate.

## Screenshot capture

Request a primary-window capture with `game.capture`:

```json
{"schema_version": 1, "file_name": "system-overview.png"}
```

The file name is restricted to a flat `.png` name and saved under `captures/`. The response means capture was scheduled; the PNG appears after Bevy completes the next render capture.

## Live examples

PowerShell can send a single command without an external HTTP client:

```powershell
$request = @{
    jsonrpc = '2.0'
    id = 1
    method = 'game.action'
    params = @{
        schema_version = 1
        request_id = 'freeze-scene-01'
        action = @{ type = 'pause_time' }
    }
} | ConvertTo-Json -Depth 8 -Compress

Invoke-RestMethod -Uri 'http://127.0.0.1:15702/' -Method Post `
    -ContentType 'application/json' -Body $request
```

## Limits

This first schema covers the implemented system-view navigation, scale selection and sandbox-clock pause/resume controls. It deliberately does not offer arbitrary component access. As game domains gain player actions, they should add typed actions and read-only inspect data through this same surface. The renderer and window are still required for screenshots; simulation and action logic remain usable without a GUI.
