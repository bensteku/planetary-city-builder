# Simulation actions

This page covers `cycle_simulation_speed`, `toggle_pause`, `pause_time`, `resume_time` and `set_simulation_time`. Their JSON fields are listed in the [command API index](../../command-control.md).

`cycle_simulation_speed` advances through 1 second, 3 seconds, 1 minute, 1 hour, 6 hours, 12 hours, 1 day and 1 week of sandbox time per real second. It changes the selected rate without unpausing a paused clock.

`toggle_pause` changes pause state and preserves the selected rate. `pause_time` and `resume_time` set the state directly, so repeating either action has the same effect as issuing it once.

`set_simulation_time` takes an absolute, finite, nonnegative `elapsed_seconds` value in sandbox seconds. It seeks the sandbox clock and aligns the ring presentation clock to that time. Use it before pausing when a reproducible orbital phase is needed.

The shared queue applies these actions in submission order. A `queued` receipt is not evidence that the clock change has been applied; check `game.command_status` for `completed` or `rejected`.
