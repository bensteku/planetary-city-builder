# Planetary City-Builder

M1.3 orbital-system scene with a preliminary adaptive display-scale spike, using Rust 1.100.0 and Bevy 0.20.1.

## Requirements

- Rust toolchain from `rust-toolchain.toml` (installed through `rustup`)
- Windows MSVC C++ build tools and a Windows SDK
- A graphics driver capable of running Bevy's 3D renderer

The first Cargo build downloads and compiles Bevy and its renderer dependencies, so it can take several minutes.

## Build and run

```powershell
cargo check --locked
$env:RUST_LOG = "bevy_diagnostic=info"
cargo run --release --locked
```

The GUI application opens a seeded star system with moving planets and moons and their elliptical orbit paths. Default planet inclinations are randomized between 0 and 2 degrees relative to the system ecliptic; the range is configurable through `GenerationConfig`. Distances are compressed and body sizes exaggerated for legibility; physical values remain available in the headless system summary. The sandbox advances one simulated day per real second by default. Frame-time logs are diagnostics, not a performance benchmark.

### M1.3 controls

- Left-click a body to select it and move into a close-up. The selected body is marked with a ring.
- Left-drag horizontally to change azimuth around the system's ecliptic normal; drag vertically to change elevation above or below the ecliptic.
- Right-drag to pan.
- Use the mouse wheel to zoom.
- Press `S` to cycle adaptive, presentation and physical scales. Adaptive scale blends with zoom distance whether or not a body is selected, keeps slight exaggeration at closest zoom, and applies more gradual transitions.
- Press Space to pause or resume sandbox time.
- Press Escape to return to the saved system overview. In overview, Escape clears the selection.
- A moon close-up frames the moon with its parent and orbital path.
- Camera zoom stops at body surfaces, and panning slides along them. Panning is bounded by the current system extent. Zoom limits are based on body size: Pluto-sized worlds may fill most of the view, while large bodies stay smaller.

### Development command API

The local HTTP control interface is opt-in and uses the same typed action executor as the normal controls:

```powershell
cargo run --features dev-control -- --control-http
```

It binds to `127.0.0.1:15702` and exposes only the game-specific command, status, inspection, scenario and screenshot methods. See [docs/command-control.md](docs/command-control.md) for the versioned JSON API and [scenarios/navigation-smoke.json](scenarios/navigation-smoke.json) for a runnable camera scenario.

## Checks

```powershell
cargo fmt --check
cargo check --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## M1.1 headless system generation

Generate and print the deterministic default system without opening a window:

```powershell
cargo run --locked --bin system_summary -- --seed 42 --system-id 1
```

The generator, analytic orbit evaluator, clock, and ECS integration are in the library, so domain tests run without starting Bevy's renderer:

```powershell
cargo test --locked
```

Run `cargo run --release --locked` separately when you intend to open and inspect the GUI scene.

Commit `Cargo.lock` with the application so these commands use the resolved dependency graph.

## Version-matched references

- [Bevy 0.20.1 API and feature profiles](https://docs.rs/bevy/0.20.1/bevy/)
- [Bevy 0.20.1 simple 3D scene example](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/3d/3d_scene.rs)
- [Bevy 0.20.1 Gizmos API](https://docs.rs/bevy/0.20.1/bevy/gizmos/prelude/struct.Gizmos.html)
- [Bevy 0.20.1 Time API](https://docs.rs/bevy/0.20.1/bevy/prelude/struct.Time.html)
- [Bevy Windows setup](https://bevy.org/learn/quick-start/getting-started/setup/)
