# Visual capture handbook

Read this file in full before setting up or taking any game capture. A game screenshot requires the user's explicit authorization in the current turn; permission expires at the end of that turn and must be renewed later. Without it, do not set up, request, take or review a game capture, and do not use another screen-capture method. You may say a capture could help or ask the user to authorize one. When authorized, use only the game's automated `game.capture` feature. Launching the game and querying its data through the API remain permitted without capture authorization.

Captures are evidence for a specific visual question; frame the scene for that question and verify camera state before judging the image.

## Start and control the game

From the repository root, start the game with the live command API enabled:

```powershell
cargo -j1 run --release --features dev-control -- --control-http
```

Use `http://127.0.0.1:15702/`. Confirm the listener belongs to the process just started; a stale game process can return state from an earlier run. Use the game RPCs for navigation, time, lighting and authorized capture, not a desktop or browser screenshot.

The API uses JSON-RPC 2.0. Start with `game.describe` and `game.inspect`. Mutations use `game.action` with the current schema version from the [command API index](command-control.md), a fresh `request_id`, and an action. The first receipt is usually `queued`; poll `game.command_status` until the action is `completed` or `rejected` before relying on its result.

Useful actions:

- `focus_body` with a stable body ID such as `system-1/planet-1` or `system-1/planet-1/moon-0`.
- `return_to_overview` to restore the system view.
- `orbit_camera`, `pan_camera`, and `zoom_camera`; positive `wheel_steps` zoom in, negative steps zoom out.
- `set_simulation_time` with an exact `elapsed_seconds`, followed by `pause_time`. `resume_time` starts it again.
- `set_ambient_light` to apply temporary debug fill.
- `game.capture` to save a PNG under `captures/`.

Example JSON-RPC envelope for an action:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "game.action",
  "params": {
    "schema_version": 8,
    "request_id": "capture-freeze-01",
    "action": { "type": "set_simulation_time", "elapsed_seconds": 0.0 }
  }
}
```

The shared JSON-RPC envelope and method/action names are in the [command API index](command-control.md). `game.describe` provides current runtime metadata; this handbook owns the capture workflow.

## Verify the camera and lighting

Before interpreting a capture, inspect `navigation.camera.world_transform` and the selected body's `display_position`. Confirm the target matches the intended body, the body is in front of the camera, and the camera mode and distance fit the requested view. If the image is unexpectedly dark or shows only a texture patch, check the camera pose and lighting before concluding that rendering failed.

For a natural in-game lighting review, show the lit hemisphere. From `game.inspect`, take the camera position and planet display position. Their difference points from the planet toward the visible side. Compare it with the direction toward the star. For multiple stars, use the luminosity-weighted direction of the stellar group (each star contributes in proportion to luminosity divided by distance squared). The dot product should be positive for the camera-facing side to receive direct light. Keep lighting and exposure unchanged between comparisons.

For inspecting surface detail from any side, the existing `set_ambient_light` action can add temporary neutral fill. First record `ambient_light.color_srgb` and `ambient_light.brightness` from `game.inspect`; set a white fill (for example `[1, 1, 1]` at brightness `2.0`) and restore the recorded values when done. Label such captures as debug-lit: ambient fill is useful for seeing shadowed detail, but does not represent the natural scene.

## Frame the capture for the question

- **Fine shader detail:** Use a close-up of a well-lit surface area. A whole sphere is not required; keep enough visible scale to judge texture and avoid mistaking the dark hemisphere for missing detail.
- **Temporal change:** Capture multiple PNGs at explicit elapsed times with the same camera, lighting and framing. A single still cannot establish motion. Record the timestamps in filenames or notes.
- **Large or global features, including major storms:** Show the entire planetary disk with margin. Rotate or choose a simulation time that puts the feature on the visible hemisphere, and verify that the planet's edge is in frame. Do this in reasonable increments with a failure stop (i.e. if you are looking for a major storm on a gas planet, perform timesteps equivalent to e.g. 4 quarter rotations and capture; if none of the images show the sought after global feature, stop and report to the user, if one does rotate if into frame and then start your actual investigation). A close surface patch cannot establish a feature's global size or placement.

After focusing or changing the camera, wait for navigation transitions to finish and inspect the resulting pose. For every capture, confirm that the RPC reports it was scheduled and that the PNG was written. Use a descriptive flat `.png` filename under `captures/`.
