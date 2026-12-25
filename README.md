# Planetary City-Builder

M1.5 procedural-appearance preview over the physical-system and generation sandbox, using Rust 1.100.0 and Bevy 0.20.1. See [the M1.5 implementation record](docs/milestones/M1.5.md) for scope and remaining review work.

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

The GUI application opens a seeded analytic system with elliptical planetary and moon orbits. Generation uses blendable Solar-System-informed profiles and can produce hierarchical multiple-star systems. Every body has a deterministic spin pole, signed angular speed and epoch phase. Surface palettes and patterns are stable for a system seed and body ID; gas-giant bands are restrained except for rare soft Jovian profiles. Distances are compressed and body sizes exaggerated for legibility; physical values remain available through the headless summary and the development inspect API. The sandbox advances one simulated day per real second by default. Frame-time logs are diagnostics, not a performance benchmark.

### Current system controls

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
cargo -j1 run --release --features dev-control -- --control-http
```

It binds to `127.0.0.1:15702` and exposes only the game-specific command, status, inspection, scenario, habitability query and screenshot methods. Schema version 4 includes typed edits for body mass, radius, stellar luminosity, spin and body/frame orbits, seeded regeneration with profile weights and overrides, and the potential-habitability overlay action. See the [command API index](docs/command-control.md) for JSON shapes and action names; it links to focused action details. The [navigation smoke scenario](scenarios/navigation-smoke.json) and [habitability overlay scenario](scenarios/habitability-overlay.json) are runnable examples.

## Checks

```powershell
cargo fmt --check
cargo check --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## Headless system inspection

Generate and print deterministic physical parameters without opening a window:

```powershell
cargo run --locked --bin system_summary -- --seed 42 --system-id 1
```

The generator, analytic orbit and spin evaluators, clock, and ECS integration are in the library, so their model tests do not require Bevy's renderer.

Run `cargo run --release --locked` separately when you intend to open and inspect the GUI scene.

Commit `Cargo.lock` with the application so these commands use the resolved dependency graph.

## Version-matched references

- [Bevy 0.20.1 API and feature profiles](https://docs.rs/bevy/0.20.1/bevy/)
- [Bevy 0.20.1 simple 3D scene example](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/3d/3d_scene.rs)
- [Bevy 0.20.1 Gizmos API](https://docs.rs/bevy/0.20.1/bevy/gizmos/prelude/struct.Gizmos.html)
- [Bevy 0.20.1 Time API](https://docs.rs/bevy/0.20.1/bevy/prelude/struct.Time.html)
- [Bevy Windows setup](https://bevy.org/learn/quick-start/getting-started/setup/)
