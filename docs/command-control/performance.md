# Frame-time performance query

`game.performance` returns the current Bevy frame count and the bounded history of frame-time measurements from `FrameTimeDiagnosticsPlugin`.

```json
{
  "schema_version": 1
}
```

The response contains `frame_count`, `frame_time_history_capacity`, `first_frame_count`, and `recent_frame_times_ms`. The array is ordered from oldest to newest; its first value corresponds to `first_frame_count`, and each following value corresponds to the next frame. Values are in milliseconds. Use repeated samples of this query to compute workload percentiles without downloading the larger `game.inspect` payload.

The query is read-only and available only through the opt-in development control interface. Frame times include synchronous work performed by game actions, including a scene rebuild.
