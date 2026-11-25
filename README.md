# Planetary City-Builder

M1.2 analytic orbital-system scene using Rust 1.100.0 and Bevy 0.20.1.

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

The GUI application opens a seeded star system with moving planets and moons and their elliptical orbit paths. Distances are compressed and body sizes exaggerated for legibility; physical values remain available in the headless system summary. The sandbox advances one simulated day per real second by default. Frame-time logs are diagnostics, not a performance benchmark.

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
