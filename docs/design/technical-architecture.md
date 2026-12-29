# Technical architecture

## 8. Technical architecture

### 8.1 Engine and language (DECIDED)

- Rust, with Bevy as the starting engine and `bevy_ecs` as the initial ECS foundation.
- Prefer stable Rust and a pinned, compatible Bevy release, with committed `Cargo.lock` for the application. This repository currently pins Rust 1.100.0 and Bevy 0.20.1. Confirm version-specific APIs against the installed dependency's documentation; do not assume unversioned quick-start snippets match the lockfile.
- Start using Bevy's standard rendering, window/input, assets, scheduling and other suitable subsystems. Its modularity lets us introduce specialized pipelines or use its underlying wgpu facilities when necessary.
- Do not write our own general-purpose ECS, graphics abstraction, asset pipeline or engine fork initially. We own the domain model, generation, statistical simulation and specialized rendering/streaming behavior. Replace generic infrastructure only when a concrete requirement or measured bottleneck warrants it.
- Desktop PC is the intended platform. Initial validation used Windows/MSVC and Vulkan; supported operating systems, required graphics backends and reference hardware remain to be agreed with the project owner.

Performance and scalability take precedence over conventional developer convenience. AI assistance is central to the development model, but does not remove the cost of complexity, poor abstractions, concurrency errors or debugging GPU problems.

### 8.2 ECS-first, not ECS-exclusive

Use ECS from the first milestone, with data-oriented components and explicit system scheduling. Persistent domain state and visual proxy entities must be distinguishable. The initial implementation may use one Bevy World with clear component/system boundaries; do not introduce multiple ECS worlds, a generalized engine abstraction or a full custom scheduler without a concrete need. The future authoritative simulation must be runnable headlessly without creating a graphics device.

| Workload | Candidate representation |
|---|---|
| Stars, planets, moons, settlements, buildings, tracked transports | ECS components, stable domain IDs, shared type definitions |
| Global and local height, climate and biome data | Contiguous numeric arrays, chunked grids or compressed immutable data |
| Terrain LOD and visibility | Spatial hierarchies; GPU processing where beneficial |
| Roads and utilities | Compact adjacency/edge structures and specialized graph kernels |
| Production, commodity flows and aggregate demand | Dense or sparse arrays, batched kernels; ECS ownership where useful |
| Render assets | Shared meshes/materials, GPU buffers, independently managed visual lifetime |

Do not turn every terrain vertex, climate cell, local pedestrian or unit of goods into an ECS entity. Avoid archetype fragmentation, hot-loop heap allocation, excessive copies, redundant state and unnecessarily broad mutable resource access that serializes systems. Prefer hot/cold data separation, predictable layouts, explicit ownership and bounded work. These are design directions, not justification for premature unsafe code or a blanket ban on ordinary allocations outside hot paths.

### 8.3 Conceptual ownership and execution

Authoritative global state → owned system data and generated records → derived views → presentation extraction → engine renderer. The global state owns generated systems; each system carries its stable identity and global/interstellar localization while its internal physical model remains system-local. User input submits commands that change authoritative state; the renderer does not become an alternative source of truth. Keep generated definitions separate from transient runtime caches and scene entities. Each subsystem should declare what data it owns, reads and writes.

Different work runs at different frequencies: camera and visual presentation per frame; orbital position evaluation as needed; streaming decisions at an appropriate cadence; economic and urban growth later on their own simulation schedules. Parallelize independent numerical kernels and generation work when justified. Avoid holding world/resource locks across expensive work or doing per-frame full-world scans when work can be limited to changed or relevant state.

### 8.4 Shared action and scripting interface (DECIDED)

Every important player-level action must be available through ordinary in-game controls, offline scripts/scenarios, and a live development command interface. These are different input channels for the same typed actions: they must enter the same validation, state-transition and command-application implementation. A script-only shortcut that directly mutates ECS state does not verify the real player action and is not an acceptable substitute.

The shared interface represents meaningful game actions, not every internal Bevy operation or implementation detail. Initial camera actions include pan, orbit, zoom, focus/select, return to overview and scale-mode changes. As the game grows, extend the same contract to generation settings and regeneration, system/body navigation, terrain edits, road and utility placement, construction, simulation controls, and other important player actions. Provide corresponding read-only state queries so a scenario can inspect results, including camera state, selected stable IDs and relevant world state.

Feature coverage applies to every supported feature, not just its primary flow: every supported feature-level action or manipulation and every feature-level data/state query must be available through the shared typed interface and the optional HTTP control surface. A new feature is not ready for scenario and debug use while supported operations or state remain accessible only through an in-game UI or internal ECS access. Expose these as allowlisted `game.*` commands and read-only queries that use the same validation and behavior as ordinary controls; internal engine operations do not need public endpoints.

Commands should target stable domain identifiers rather than persistent ECS entity handles. Validate arguments and preconditions at the command boundary, return structured success/error results, and apply state changes at an explicit update or simulation boundary. The offline runner, live development interface and normal controls must preserve command ordering and call the same implementation. Simulation effects use explicit game time; rendering and camera scenarios record the frame/time inputs needed to reproduce their result.

Offline scenarios should run without a graphics device when they exercise only generation or authoritative world logic. Visual scenarios use the normal renderer with controlled seed, settings, viewport and command sequence, then capture images alongside enough run metadata to reproduce them. The live control channel sends commands into the running application; it must not mutate the Bevy world from an I/O thread or expose arbitrary code execution. Keep that channel local and development-only unless a later product requirement justifies otherwise.

Begin with serializable typed commands and a small versioned scenario format. Do not build a custom scripting language until concrete scenario needs exceed what data-driven command sequences can express.

**M1 transport decision:** use Bevy Remote Protocol's JSON-RPC HTTP transport for development control, behind the opt-in `dev-control` Cargo feature and `--control-http` run argument. Bind to loopback. Replace Bevy's generic ECS methods on both main and render worlds with a small `game.*` allowlist; never expose arbitrary component/resource mutation through the game control surface. Version the game payload independently of BRP. Normal controls, single live commands and scenario steps enter the same bounded main-world action queue and executor. Scenarios are ordered JSON action lists with optional frame waits; explicit sandbox-time setting and pause/resume actions plus read-only inspection support repeatable visual captures. The first scenario runner is rendered and window-backed; a headless scenario runner remains a separate future capability for commands that do not require presentation.

Request shapes and the current action inventory are in the compact [command API index](../command-control.md). Action validation and side effects are documented by command family; read only the relevant detail page for the operation being changed.

### 8.5 Code organization (PROVISIONAL)

Favor a small project, with modules rather than speculative micro-crates. Separate headless logic from rendering and UI in dependency direction. The current implementation is organized under `src/universe/`, `src/presentation/` and `src/starfield.rs`; see the [M1 final report](../milestones/M1-final.md) for a feature map. The following conceptual layout is guidance for future responsibilities, not a mandatory scaffold:

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
AGENTS.md
DESIGN.md
src/
  main.rs           # Bevy app composition, entry point
  lib.rs            # reusable, testable game modules
  universe/         # domain IDs, body definitions, time, generation
  navigation/       # selection, camera, presentation scale/transition state
  presentation/     # render proxies, procedural materials, visual assets
  sandbox/          # scenarios, command adapters and diagnostics as needed
tests/             # integration tests / deterministic fixtures (as needed)
benches/           # reproducible workloads (as needed)
docs/              # decisions and current milestone notes (as needed)
```

Keep module boundaries meaningful, not formalistic. A separate workspace crate for pure generation/headless testing is reasonable once it solves an observed dependency or build problem. Do not create empty modules or elaborate plugin systems for future gameplay just because they appear in this design.

## 9. Performance and verification

### 9.1 Operating principles

**DECIDED.** Treat performance as a foundational constraint. Favor reducing work and memory traffic before optimizing individual operations. CPU simulation/streaming costs are expected to be critical; the GPU may independently become the bottleneck for atmospheres, terrain, shadows and dense urban rendering. Profile both. ECS, Rust and a custom pipeline are not proof of speed.

Measure optimized builds, on identified hardware and settings. Use frame-time percentiles (p50, p95, p99), spikes, memory high-water marks, generation latency, and reproducible workloads. Separate CPU time from GPU time where tooling permits. Distinguish debug, release, vsync-limited and uncapped results. Compare identical seeds, workloads and quality settings when evaluating alternatives.

**PROVISIONAL** reference target for later design: mainstream desktop gaming PC, 6–8 modern CPU cores, 16 GB system RAM (32 GB preferred), 8 GB VRAM, SSD, 1440p at 60 FPS (16.67 ms frame budget). No mandatory ray tracing. These are discussion targets, not validated requirements or promises. Agree on actual hardware and test settings before setting hard thresholds. An early stellar scene should leave substantial headroom for future features; a scene that barely reaches 60 FPS is not a successful performance foundation simply because the target is met.

### 9.2 Tests and benchmarks over time

| Workload | Purpose |
|---|---|
| Seeded system generation and repeated regeneration | Determinism, generation latency, allocation/resource lifetime |
| Offline scenarios and live command execution | Same action semantics across input channels; ordered results and reproducible state snapshots |
| Analytical orbits over varied elapsed times | Numeric stability, parent relationships, no integration drift |
| System and planetary camera traversal | Frame pacing, precision, resource churn |
| Terrain tiles across LODs and face boundaries (M3) | Spatial consistency, generation latency, no cracks |
| Promote/edit/unload/reload terrain (M3) | Persistence and correct reconstruction |
| Dense placeholder objects (M7) | Separate logical and visual scale; streaming and culling |
| Large statistical economy (later) | Batch throughput, conservation, off-screen equivalence |
| Tracked freight services (later) | Temporal correctness, manifest accounting, bounded scheduling |

Begin with lightweight automated tests and a repeatable profiling scene. Add synthetic large workloads when they inform a specific architectural choice; do not benchmark an irrelevant toy ECS workload and extrapolate whole-game performance. Avoid flaky wall-clock assertions in ordinary correctness CI; report performance separately unless a stable reference environment exists.

## 15. Reference starting points

Use official sources and version-matched examples when implementation begins. These links are starting points, not a substitute for inspecting the selected dependencies.

- Bevy engine and its modular/data-oriented design: https://bevy.org/learn/quick-start/introduction/
- Bevy release announcements: https://bevy.org/news/ (0.20 announced 2026-10-08)
- Bevy setup: https://bevy.org/learn/quick-start/getting-started/setup/ (unversioned; confirm against selected release)
- Bevy learning, examples and migration guide entry points: https://bevy.org/learn/
- Versioned Rust API documentation: https://docs.rs/bevy/ (select the pinned version)
- Bevy source and examples: https://github.com/bevyengine/bevy (use matching release tag)
- OpenAI Codex workflow and repository guidance: https://developers.openai.com/cookbook/examples/codex/iterating-development-workflows-with-codex

---

