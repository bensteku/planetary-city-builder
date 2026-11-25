# Planetary City-Builder

M1.0 engine smoke test using Rust 1.100.0 and Bevy 0.20.1.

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

The application opens a window with a lit sphere against a dark background. Close the window to exit. The log filter enables frame-time and FPS output even when the shell has a more restrictive `RUST_LOG` setting. These are smoke-test diagnostics, not a performance benchmark.

## Checks

```powershell
cargo fmt --check
cargo check --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --release --locked
```

## M1.1 headless system generation

Generate and print the deterministic default system without opening a window:

```powershell
cargo run --locked --bin system_summary -- --seed 42 --system-id 1
```

The generator and ECS integration are in the library, so domain tests run without starting Bevy's renderer:

```powershell
cargo test --locked
```

The default `cargo run --release --locked` command above still opens the M1.0 smoke-test window.
Only run that GUI command when a visual check is intended.

Commit `Cargo.lock` with the application so these commands use the resolved dependency graph.

## Version-matched references

- [Bevy 0.20.1 API and feature profiles](https://docs.rs/bevy/0.20.1/bevy/)
- [Bevy 0.20.1 simple 3D scene example](https://github.com/bevyengine/bevy/blob/v0.20.1/examples/3d/3d_scene.rs)
- [Bevy Windows setup](https://bevy.org/learn/quick-start/getting-started/setup/)
