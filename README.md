# Planetary City-Builder

M1 is closed. The current build is a seeded stellar-system sandbox with single, binary and hierarchical triple systems, procedural body appearances, system navigation, and a provisional starfield and potential-habitability screen. M2 is the interstellar system model and navigation milestone. See the [M1 final report](docs/milestones/M1-final.md) for delivered behavior, caveats and source locations.

## Requirements

- Rust toolchain from `rust-toolchain.toml` (installed through `rustup`)
- Windows MSVC C++ build tools and a Windows SDK
- A graphics driver capable of running Bevy's 3D renderer

The first Cargo build downloads and compiles Bevy and its renderer dependencies, so it can take several minutes.

## Build and run

```powershell
cargo -j1 check --locked
$env:RUST_LOG = "bevy_diagnostic=info"
cargo -j1 run --release --locked
```

The GUI application opens a seeded analytic system with up to three ordinary stars arranged around bodies or structural barycentres, plus planets and major and minor moons. Single-center systems can also generate brown dwarfs, white dwarfs, neutron stars and black holes. Physical values remain separate from compressed display mappings and are available through the headless summary and development inspect API. The full keyboard map is in [the development controls reference](docs/dev-key-toggles.md). Frame-time logs are diagnostics, not a performance benchmark.

### Current system controls

System navigation supports body selection and focus, orbit, pan, zoom, overview return, simulation control, indicator modes, scale modes, habitability overlay and seeded regeneration. See [the development controls reference](docs/dev-key-toggles.md) for current keyboard behavior.

### Development command API

The local HTTP control interface is opt-in and uses the same typed action executor as the normal controls:

```powershell
cargo -j1 run --release --features dev-control -- --control-http
```

It binds to `127.0.0.1:15702` and exposes only the game-specific command, status, inspection, scenario, habitability query and screenshot methods. See the [command API index](docs/command-control.md) for the current schema, JSON shapes and action names; it links to focused action details. The [navigation smoke scenario](scenarios/navigation-smoke.json) and [habitability overlay scenario](scenarios/habitability-overlay.json) are runnable examples.

## Checks

```powershell
cargo -j1 fmt --check
cargo -j1 check --locked
cargo -j1 test --locked
cargo -j1 clippy --locked --all-targets -- -D warnings
```

## Headless system inspection

Generate and print deterministic physical parameters without opening a window:

```powershell
cargo -j1 run --locked --bin system_summary -- --seed 42 --system-id 1
```

The generator, analytic orbit and spin evaluators, clock, and ECS integration are in the library, so their model tests do not require Bevy's renderer.

Run `cargo -j1 run --release --locked` separately when you intend to open and inspect the GUI scene.

Commit `Cargo.lock` with the application so these commands use the resolved dependency graph.

## Version-matched references

- [Bevy 0.20.1 API and feature profiles](https://docs.rs/bevy/0.20.1/bevy/)
- [Bevy 0.20.1 simple 3D scene example](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/3d/3d_scene.rs)
- [Bevy 0.20.1 Gizmos API](https://docs.rs/bevy/0.20.1/bevy/gizmos/prelude/struct.Gizmos.html)
- [Bevy 0.20.1 Time API](https://docs.rs/bevy/0.20.1/bevy/prelude/struct.Time.html)
- [Bevy Windows setup](https://bevy.org/learn/quick-start/getting-started/setup/)
