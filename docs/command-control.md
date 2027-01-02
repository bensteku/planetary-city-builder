# Development command API

This is the compact index for the opt-in development HTTP API. Its allowlisted `game.*` methods use Bevy Remote Protocol's JSON-RPC 2.0 envelope. The listener binds to `127.0.0.1:15702`; generic Bevy ECS read and mutation methods are not exposed.

Start the API from the repository root:

```powershell
cargo run -j1 --release --features dev-control -- --control-http
```

Every request uses an outer envelope like this example:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "game.action",
  "params": {
    "schema_version": 1,
    "request_id": "focus-01",
    "action": { "type": "focus_body", "body_id": "system-1/planet-0" }
  }
}
```

## Methods

| Method | `params` shape | Purpose |
|---|---|---|
| `game.describe` | `{}` | Runtime method, unit, setting and inspection metadata. |
| `game.inspect` | `{"schema_version": 1}` | Read-only current scene and simulation state, including settled presentation view and interstellar transition phase, target, progress and tuning, plus UI-overlay mode, habitability state and bounded summaries. |
| `game.universe` | `{"schema_version": 1,"catalog_start":0,"catalog_count":32}` | Read world provenance and a bounded stable-ID-sorted catalog page. `catalog_count` must be 1–128. |
| `game.markers` | `{"schema_version": 1,"marker_start":0,"marker_count":32,"measure_pick_at_view_center":false}` | Read the active presentation view, selected and locked system identity, interstellar camera pose, transition phase/progress/tuning, and a bounded stable-ID-sorted marker page; optionally measure the picker at viewport center. `marker_count` must be 1–128. |
| `game.habitability` | `{"schema_version": 1,"family_id":{...},"cell_start":0,"cell_count":256}` | Read a bounded row-major slice of one family grid. `cell_count` must be 1–1,024. |
| `game.performance` | `{"schema_version": 1}` | Read the frame count and bounded recent frame-time history for release workload profiling. |
| `game.action` | `{"schema_version": 1,"request_id":"unique-id","action":{...}}` | Submit one typed action. |
| `game.command_status` | `{"schema_version": 1,"request_id":"id"}` or `{"schema_version": 1,"request_ids":["id",...]}` | Read queued, completed, rejected or unknown results. Batch requests accept 1–128 IDs. |
| `game.run_scenario` | `{"schema_version": 1,"scenario_id":"unique-id","steps":[{"wait_frames_before":0,"action":{...}}]}` | Queue an ordered list of typed actions. The frame wait is optional. |
| `game.capture` | `{"schema_version": 1,"file_name":"scene.png"}` | Schedule a primary-window PNG capture. See the [capture handbook](capture-handbook.md) for its procedure and authorization rule. |

Action requests and results use schema version `1`. An action is applied by the same executor used by normal controls and scenario steps. A successful submission returns `queued`; poll `game.command_status` before relying on the result. `game.describe` is the runtime reference for the current method and setting metadata.

## Available actions

The action object is tagged by `type`; listed fields are the additional keys for that action. Actions without fields use only the `type` key. Detailed validation, side effects and preconditions live in the focused pages below.

| Action types | Fields |
|---|---|
| `orbit_camera`, `pan_camera` | `delta_physical_px: [x, y]` |
| `zoom_camera` | `wheel_steps` |
| `focus_body`, `look_at_body`, `regenerate_minor_body_appearance` | `body_id` |
| `cycle_major_body_look_target`, `return_to_overview`, `clear_selection`, `toggle_ui_overlays`, `toggle_habitability_overlay`, `cycle_scale_mode` | none |
| `set_scale_mode` | `mode`: `adaptive`, `presentation` or `physical` |
| `set_view_mode` | `mode`: `system` or `interstellar`; optional `transition_policy`: `immediate` or `animated` (defaults to `immediate`) |
| `select_system` | `system_id`: numeric stable `SystemId` from the generated catalog |
| `clear_system_selection` | none |
| `cycle_simulation_speed`, `cycle_cloud_wind_speed_multiplier`, `toggle_pause`, `pause_time`, `resume_time` | none |
| `set_simulation_time` | `elapsed_seconds` |
| `set_ambient_light` | `color_srgb: [r, g, b]`, `brightness` |
| `set_body_mass` | `body_id`, `mass_kg` |
| `set_body_radius` | `body_id`, `radius_m` |
| `set_star_luminosity` | `body_id`, `luminosity_w` |
| `set_body_spin` | `body_id`, `spin` |
| `set_body_orbit` | `body_id`, `orbit` |
| `set_frame_orbit`, `set_frame_pair_orbit` | `frame_id: {"system":1,"index":1}`, `orbit` |
| `regenerate_system` | `seed`, `config` |
| `rebuild_global_universe` | `world_seed`, complete normalized `settings` object from `game.universe` |

For action behavior, open only the relevant page:

- [Navigation and scale](command-control/actions/navigation.md)
- [Interstellar marker query](command-control/interstellar-markers.md)
- [Potential habitability](command-control/actions/habitability.md)
- [Simulation time](command-control/actions/simulation.md)
- [Appearance and cloud wind](command-control/actions/appearance.md)
- [Physical body and frame edits](command-control/actions/physical-edits.md)
- [System generation](command-control/actions/generation.md)
- [Global universe reconstruction](command-control/actions/global-universe.md)

The [global universe query guide](command-control/global-universe.md) documents `game.universe`, including catalog paging and its relationship to active-scene inspection. The [performance query guide](command-control/performance.md) documents `game.performance`.

The [interstellar marker query guide](command-control/interstellar-markers.md) documents `game.markers` and system selection state.

`game.inspect` is intentionally not enumerated here. Use its runtime result for current state, and the relevant feature guide for interpretation of specialized fields. `game.habitability` returns at most 1,024 cells per request; use `cell_start` to continue through a family. The [keyboard reference](dev-key-toggles.md) documents shortcuts separately.
