# Code structure refactor plan

**Status:** Phases 0, 1, 2, 3, and 4 complete; phase 5 pending

**Scope:** Reorganize the existing Rust source under `src/` into bounded, cohesive modules without changing game behavior or design.

## Purpose

The current source has accumulated large modules that combine several independent responsibilities. This plan turns those files into domain- and functionality-based module trees so future changes have clear ownership and remain reviewable.

The refactor is structural. It does not authorize new gameplay, a change to M1 scope, a new dependency, a save-format change, or a change to the public behavior of generation, navigation, rendering, or developer controls. The code should first be moved and divided with behavior preserved. Any discovered need for a behavioral or architectural change should be surfaced separately.

## Current source snapshot

The line counts below were taken from the current `src/` tree with `rg --count '^' src`. They include blank lines and tests in the source files.

| File | Lines | Main responsibilities currently combined |
|---|---:|---|
| `presentation/scene.rs` | 3,853 | Plugin setup, scene state and spawning, input, action application, physical edits, navigation systems, frame updates, geometry, materials, lighting, and procedural appearance |
| `universe/model.rs` | 1,174 | Stable IDs, celestial records, physical parameters, generation settings, profile blending, and validation |
| `universe/generation.rs` | 1,036 | Generation orchestration, stars and binary systems, planets, moons, spin, validation, and seeded random helpers |
| `presentation/navigation.rs` | 853 | Camera pose and transitions, body picking, ray tests, and camera collision/movement |
| `universe/orbit.rs` | 580 | Kepler evaluation, anomaly solving, hierarchical system position evaluation, and tests |
| `presentation/remote.rs` | 525 | BRP registration, command/scenario endpoints, status, scene inspection, and capture |
| `presentation/actions.rs` | 459 | Typed action definitions and validation, request/result protocol types, queueing, and command history |
| `presentation/display_scale.rs` | 408 | Physical-to-display mapping and its invariants/tests; one cohesive responsibility |
| `universe/summary.rs` | 240 | Human-readable system summary formatting |
| Remaining files | 134 or fewer | Small, bounded entry points, ECS installation, time, or module facades |

These values are a planning snapshot, not permanent targets. Recheck file sizes before and after each implementation phase.

## Design rules for the refactor

1. Use responsibility boundaries, not arbitrary line ranges. A module should own one domain concept or a cohesive operation. Do not create catch-all `utils.rs` files or move an oversized implementation into an oversized function.
2. Treat roughly 200 lines as the point to consider a further split. A cohesive module may stay above 200 lines when splitting would make ownership or navigation worse.
3. Keep every Rust source file at or below 500 lines, including tests and committed generated source. If a file is at that limit or planned work would take it over, stop feature work in that file and reorganize it before continuing.
4. Keep `mod.rs` files small: declare child modules, re-export the existing API where useful, and compose plugins/systems. Keep implementation in the module that owns it.
5. Prefer private module items and narrow `pub(super)` interfaces. Preserve the current public paths exposed from `presentation` and `universe` unless a separate API change is explicitly approved.
6. Keep authoritative universe data independent from Bevy presentation. Keep deterministic generation, physical units, stable IDs, and the single typed action path intact.
7. Keep changes behavior-preserving and reviewable. Split a large file in several increments; do not combine the reorganization with unrelated cleanup or feature work.

## Proposed module layout

The following is the intended shape. Names can be adjusted during implementation if inspection reveals a better cohesive boundary, but each Rust file must remain within the 500-line ceiling.

```text
src/
  presentation/
    mod.rs
    actions/
      mod.rs
      action.rs
      queue.rs
    display_scale.rs
    navigation/
      mod.rs
      camera.rs
      camera_tests.rs
      collision.rs
      picking.rs
      picking_tests.rs
    remote/
      mod.rs
      commands.rs
      inspection.rs
      capture.rs
    scene/
      mod.rs
      state.rs
      setup.rs
      geometry/
        mod.rs
        orbit.rs
        sphere_mesh.rs
      input.rs
      action_execution.rs
      action_application.rs
      regeneration.rs
      body_edit.rs
      frame_edit.rs
      physical_record_edits.rs
      navigation.rs
      position_update.rs
      frame_positions.rs
      body_positions.rs
      proxy_update.rs
      orbit_visuals.rs
      tests.rs
      appearance/
        mod.rs
        cloud_wind.rs
        seed.rs
        gas_palette.rs
        gas_giant.rs
        lighting.rs
        surface.rs
        surface_features.rs
        surface_palette.rs
  universe/
    mod.rs
    ecs.rs
    time.rs
    summary.rs
    model/
      mod.rs
      constants.rs
      identity.rs
      celestial.rs
      generated.rs
      generation/
        mod.rs
        config.rs
        resolve.rs
        profiles.rs
        validation.rs
    generation/
      mod.rs
      stars.rs
      planets.rs
      moons.rs
      orbit_layout.rs
      physical.rs
      spin.rs
      validation.rs
      random.rs
    orbit/
      mod.rs
      kepler.rs
      system.rs
```

This directory-backed layout replaces the corresponding large `.rs` module files with a directory and a small `mod.rs`. Rust module declarations and re-exports should preserve existing callers, so `main.rs`, the binary, and developer-control code do not need to know where implementation moved.

## Module responsibilities

### Presentation scene

`scene/mod.rs` should define `SystemScenePlugin`, register resources and systems, and make system ordering visible. It should not contain rendering or simulation implementation.

| Module | Responsibility |
|---|---|
| `state.rs` | Scene components/resources and the presentation-side records linking stable body/frame IDs to ECS entities, proxies, and display data |
| `setup.rs` | Initial scene creation, replacement/regeneration setup, and creation of render proxies/material handles |
| `geometry/mod.rs` | Small facade for sphere-mesh and orbit-geometry helpers |
| `geometry/sphere_mesh.rs` | Shared sphere LOD mesh generation, icosphere helpers, and projected-size LOD selection |
| `geometry/orbit.rs` | Orbit path points, projected orbit radius, line tessellation, and orbit colors |
| `input.rs` | Read ordinary mouse/keyboard input and enqueue typed `GameAction` values; do not directly mutate authoritative domain state |
| `action_execution.rs` | Drain the bounded typed-action queue and route each action to its shared application path |
| `action_application.rs` | Validate and apply non-physical player actions; route physical edits to the body/frame edit handlers |
| `regeneration.rs` | Replace scene entities and presentation data after a validated regeneration request |
| `body_edit.rs` | Apply validated edits to body physical properties and spin/orbit values |
| `frame_edit.rs` | Apply orbital-frame orbit and pair-orbit edits |
| `physical_record_edits.rs` | Shared child/frame relationships, barycentric splitting, record validation, and write-back helpers |
| `navigation.rs` | Advance the navigation state, compute anchors/focus targets, retarget focus across scale modes, and update the camera transform |
| `position_update.rs` | Clear the frame/body presentation caches and compose the ordered frame then body position passes |
| `frame_positions.rs` | Evaluate hierarchical orbital-frame positions, physical coordinates, and frame bounds |
| `body_positions.rs` | Evaluate body positions/radii, illumination gains, and hierarchical orbit bounds |
| `proxy_update.rs` | Update body proxy transforms, rotation, appearance uniforms, projected-size LOD, and mesh handles from presentation state |
| `orbit_visuals.rs` | Update orbit path visibility/geometry and star-light transforms/intensity |
| `appearance/surface.rs` | Surface appearance record and final assembly from palette and feature stages |
| `appearance/surface_palette.rs` | Stable body palettes and versioned gas-giant style and jet streams |
| `appearance/surface_features.rs` | Seeded crater and storm feature placement and profile construction |
| `appearance/gas_giant.rs` | Gas-giant bands, storms, palettes, and appearance traits |
| `appearance/gas_palette.rs` | Color-space conversion, palette variation, storm colors, and whimsical palette sampling |
| `appearance/cloud_wind.rs` | Cloud-wind speed controls, continuous phase tracking, and cloud-wind phase evaluation |
| `appearance/seed.rs` | Stable appearance seed derivation and deterministic appearance random sampling |
| `appearance/lighting.rs` | Solar-mapped material extension/uniform definitions, material setup, and presentation illumination calculations |
| `tests.rs` | Scene-owned headless system coverage |

The existing `animate_system_scene` is the main structural risk. Its position evaluation, per-body material/LOD work, orbit visuals, and star-light work should become separately named, bounded operations. Prefer separate Bevy systems when their data access and ordering make that clear. If keeping one ordered Bevy system is safer, have it call focused helpers with explicit inputs. In either case preserve the current update order and avoid adding unnecessary copies or synchronization.

Scene state types shared by sibling modules should have the narrowest visibility that works. Keep appearance generation deterministic from the same inputs and preserve the versioned seed streams. Keep physical orbit values authoritative; presentation scale and shader data must remain render-side concerns.

### Universe model and generation configuration

`model/mod.rs` should re-export the same types currently exposed through `universe/mod.rs`.

| Module | Responsibility |
|---|---|
| `constants.rs` | Shared physical constants and bounded model/generation limits |
| `identity.rs` | `SystemId`, `BodyPath`, `BodyId`, `OrbitalFrameId`, parsing/formatting, and serde representations |
| `celestial.rs` | `BodyKind`, `OrbitElements`, `SpinState`, `BodyRecord`, and `OrbitalFrameRecord` |
| `generated.rs` | `GeneratedSystem` and related immutable generated output records |
| `generation/config.rs` | User-facing generation ranges, overrides, gas giant appearance settings, profile weights, config/defaults, resolved config record, and config errors |
| `generation/resolve.rs` | `GenerationConfig::validate` and `resolve`, including blending profile distributions and applying overrides |
| `generation/profiles.rs` | Internal profile definitions and profile tendency values |
| `generation/validation.rs` | Reusable validation helpers for ranges, probabilities, eccentricity, inclination, and appearance settings |

The current model mixes two stable concepts: celestial/world records and configuration policy for generation. Separating them should make physical records easier to find without hiding generation policy. `GenerationConfig::resolve` may remain a few hundred lines if cohesive; its profile values and field validation helpers should not inflate that file.

### Universe generation algorithm

Keep `generate_system` as the public entry point. It should coordinate generation and stable assembly but delegate each substantive stage to a domain module.

| Module | Responsibility |
|---|---|
| `generation/stars.rs` | Star properties, star identity paths, multiple-star and pair orbit generation, barycentric component assignments |
| `generation/planets.rs` | Planet count/orbit spacing and planet kind/physical/orbit record creation |
| `generation/moons.rs` | Stable moon-orbit bounds, capacity/allocation, and moon record creation |
| `generation/orbit_layout.rs` | Planet orbital spacing, stable moon-orbit annuli, and orbit-element construction shared by planet and moon generation |
| `generation/physical.rs` | Mass derivation from radius and density, plus shared finite-value and body-bound checks |
| `generation/spin.rs` | Spin generation, tilt sampling, tidal lock calculations, and phase/direction selection |
| `generation/validation.rs` | Validation of completed generated bodies and orbital structures |
| `generation/random.rs` | Stable seed-to-stage streams and shared range/count sampling helpers |
| `generation/mod.rs` | Public error and entry-point API plus orchestration of the stages above |

Do not change stage identifiers, seed derivation, random stream partitioning, iteration order, or sorting while moving code. These details affect deterministic output and should be changed only under a separate design decision with corresponding versioning and tests.

### Orbit evaluation

| Module | Responsibility |
|---|---|
| `orbit/kepler.rs` | Single-orbit position evaluation, orbital coordinates, eccentric anomaly solver, and the associated evaluation error |
| `orbit/system.rs` | Parent/frame graph traversal, hierarchical composition, body/frame position output, and system-position errors |
| `orbit/mod.rs` | Re-export the current public position and evaluator API |

Keep unit tests beside the relevant evaluator. Preserve the distinction between physical parent-relative evaluation and display mapping, which remains in presentation code.

### Navigation, action queue, and remote control

The existing `presentation/navigation.rs` should divide into:

- `camera.rs`: `CameraPose`, `NavigationState`, focus/return transitions, interruption, and pan/orbit/zoom rules.
- `camera_tests.rs`: camera pose, focus transition, interruption, pan, and zoom regression tests.
- `picking.rs`: pick rays/candidates, body picking/tolerance, ray-sphere intersection, and tie-breaking.
- `picking_tests.rs`: exact-hit ordering and subpixel selection tests.
- `collision.rs`: body collision radii and camera clipping/sliding helpers.
- `mod.rs`: narrow re-exports required by scene systems and tests.

The existing `presentation/actions.rs` should divide into:

- `action.rs`: the typed `GameAction`, its validation, and serialized request/result/status data that form the command contract.
- `queue.rs`: bounded pending queue, local and remote submissions, frame delays, duplicate request protection, and command history.
- `mod.rs`: internal facade for scene and remote modules.

The action split must preserve the architectural invariant that ordinary input, offline scenarios, and live development commands all validate and apply the same typed action. A transport endpoint must enqueue an action; it must not gain a second direct state-mutation implementation.

The existing `presentation/remote.rs` should divide into:

- `commands.rs`: describe, scenario execution, submit action, and command status endpoints.
- `inspection.rs`: scene/system state query and response formatting.
- `capture.rs`: capture request validation, capture endpoint, and filename rules.
- `mod.rs`: feature-gated BRP method registration and any small shared response helpers.

Keep all remote implementation behind the existing `dev-control` feature. `capture.rs` moves code only; any later capture setup or screenshot work must continue to follow `docs/capture-handbook.md`.

### Files to retain as cohesive modules

Do not split a file just because it is above 200 lines. `display_scale.rs` (408 lines) expresses one physical-to-display mapping contract, and `summary.rs` (240 lines) is one formatter with focused helpers. They can remain intact unless future changes reveal distinct responsibilities. Keep the smaller entry points and modules (`main.rs`, `lib.rs`, `ecs.rs`, `time.rs`, and the two existing module facades) bounded and direct.

## Suggested implementation sequence

Each phase should be a separate, reviewable change. If a phase uncovers a need for behavior or API changes, pause that change and present the decision separately.

### Phase 0: Establish the refactor baseline

1. Confirm the working tree and existing user changes before editing.
2. Record current build/test results and the public module paths/re-exports for `presentation` and `universe`.
3. Capture deterministic generation fixtures or canonical summaries from existing tests before moving generation code. Record current behavior for the existing navigation/action scenarios where available.
4. Recount files under `src/` and note any current file already over 500 lines; those files require restructuring before feature additions.

### Phase 1: Split universe model definitions

1. Convert `model.rs` into `model/mod.rs` and the identity, celestial, generated-output, and generation configuration modules above.
2. Keep existing public re-exports intact in `model/mod.rs` and `universe/mod.rs`.
3. Run formatting, compilation, and model/config tests. Confirm serialization representations and validation behavior have not changed.

### Phase 2: Split orbit and generation logic

1. Convert `orbit.rs` into the Kepler and hierarchical system evaluator modules. Preserve parent-relative math, errors, public exports, and test coverage.
2. Convert `generation.rs` into the orchestrator and star/planet/moon/spin/validation/random modules.
3. Compare generated canonical body data for fixed seeds/configs against the Phase 0 baseline. Verify generation remains headless and deterministic.
4. Keep stage-level generation responsibilities explicit; do not create a general-purpose generator framework.

#### Phase 2 completion record

The former `universe/orbit.rs` and `universe/generation.rs` implementations are now directory-backed module trees. `universe/orbit/mod.rs` keeps the existing evaluator exports, while `universe/generation/mod.rs` retains `GenerationError`, the public `generate_system` entry point, and stage orchestration. `universe/mod.rs` and its public re-exports did not need caller-facing changes.

Orbit evaluation is split between `orbit/kepler.rs` (single-orbit coordinates, Kepler solving, and its tests) and `orbit/system.rs` (hierarchical frame traversal, composition, and system-position tests). Generation is split by domain responsibility across `stars.rs`, `planets.rs`, `moons.rs`, `spin.rs`, `validation.rs`, and `random.rs`; inspection showed that shared orbital layout and physical derivation/checks were cohesive responsibilities of their own, so they live in `orbit_layout.rs` and `physical.rs`. Module interfaces remain private or `pub(super)` except for the preserved facade API.

The generation move preserved the stage identifiers, seed derivation, random stream partitioning, iteration order, and body assembly order. Fixed-seed canonical summaries were captured before the split for seed 0 with two stars and seed 13 with three stars, then compared after the split alongside the Phase 0 seed 42 summary. All three outputs matched exactly.

All new Phase 2 Rust files are below 500 lines. The largest are `orbit/system.rs` (317 lines), `orbit/kepler.rs` (270), and `generation/stars.rs` (237); each owns a cohesive evaluator or generation stage. Other generation modules range from 35 to 197 lines. The additional `orbit_layout.rs` and `physical.rs` files keep shared domain rules explicit rather than expanding the stage orchestrator.

Verification completed for this phase:

- `cargo fmt --check` passed.
- `cargo check` and `cargo check --features dev-control` passed.
- `cargo clippy --all-targets --all-features` exited successfully with warnings. The warnings include existing findings in untouched presentation modules and remaining complexity/derivable-implementation warnings in moved generation/model code; no lint was configured as a deny-level failure.
- `cargo test` ran 22 tests: 20 passed and the same two baseline navigation/headless-scene tests recorded in Phase 0 failed. No new test failure appeared in this phase.
- The canonical summaries for seeds 0, 13, and 42 matched their pre-move baselines exactly.

Phase 2 did not change generation behavior, dependencies, persistent data formats, or game-design scope. Phases 3–5 were pending at that review gate.

### Phase 3: Split navigation, actions, and remote transport

1. Move camera state/transition logic, picking, and collision into separate navigation modules.
2. Separate the action contract from the queue while keeping `GameAction` validation and queue/history semantics unchanged.
3. Separate remote command, inspection, and capture endpoint modules. Check both default-feature compilation and the `dev-control` build path.
4. Verify scripted actions still use the same queue and application path as ordinary controls.

#### Phase 3 completion record

The former `presentation/navigation.rs`, `presentation/actions.rs`, and `presentation/remote.rs` are now directory-backed module trees. Their facades preserve the existing `presentation::navigation` and `presentation::actions` paths, while `presentation::remote` continues to expose `install_http_control` only under `dev-control`.

Navigation behavior is grouped into `camera.rs` (camera pose, navigation state, transitions, and movement), `collision.rs` (camera clipping and sliding around body spheres), and `picking.rs` (rays, candidate bodies, and exact or screen-tolerant selection). Camera and picking tests moved into their respective test files so the implementation modules remain bounded. Actions are split between `actions/action.rs` (typed actions, validation, and versioned protocol records) and `actions/queue.rs` (bounded pending work, request de-duplication, scenario frame delays, and result history). Remote handlers are split into `commands.rs`, `inspection.rs`, and `capture.rs`; `remote/mod.rs` keeps method registration and small shared response helpers.

Ordinary input still submits validated `GameAction` values through `ActionQueue::push_local`. Remote requests still use `ActionQueue::submit` or `submit_scenario`, which validate each action before the same scene application system processes it. The registered BRP method names and `dev-control` feature boundary are unchanged.

All Phase 3 Rust files are below 500 lines. The largest are `navigation/camera.rs` (454 lines), `actions/queue.rs` (238), `actions/action.rs` (228), and `remote/inspection.rs` (221); each owns the camera state machine, queue semantics, action contract, or inspection response respectively. Test files and the remaining modules are below 200 lines. `presentation/scene.rs` remains at 3,853 lines and is the outstanding oversized implementation for Phase 4.

Verification completed for this phase:

- `cargo fmt --check`, `cargo check`, and `cargo check --features dev-control` passed.
- `cargo test` and `cargo test --features dev-control` each ran 22 tests: 20 passed and the same two baseline navigation/headless-scene tests recorded in Phase 0 failed. No new failure appeared.
- `cargo clippy --all-targets --all-features` exited successfully with the existing warnings in scene, the `GameAction` enum, and the previously moved generation/model code.
- `git diff --check` passed.

Phase 3 moved code without changing the action protocol, remote method surface, navigation behavior, dependencies, or persistent formats. Phases 4–5 remain pending.

### Phase 4: Decompose presentation scene

Do this incrementally, maintaining a compiling build at each step:

1. Convert `scene.rs` to `scene/mod.rs`; move shared state and plugin registration first.
2. Move sphere/orbit geometry and scene spawning/replacement into `geometry.rs` and `setup.rs`.
3. Move input, action queue processing, and typed action application into their own modules.
4. Separate body physical edits from orbital-frame/barycentric edits and write-back validation.
5. Move camera update/focus logic into `navigation.rs`.
6. Separate the large per-frame update into position evaluation, proxy/material/LOD updates, and orbit/light visuals. Preserve ordering and resource ownership.
7. Move solar-mapped material and lighting code, gas-giant appearance generation, and surface appearance assembly into `appearance/` modules. Preserve appearance versions and seed streams.
8. Keep the public `SystemScenePlugin` export unchanged and keep presentation-only code out of the authoritative universe model.

### Phase 4 completion record

`presentation/scene.rs` is now the directory-backed `presentation/scene/` module tree. `presentation/mod.rs` still exports `SystemScenePlugin` at the same path, and the scene facade preserves the feature-gated scene-state re-exports used by remote inspection. The scene root contains only declarations, narrow re-exports, resource setup, and the ordered system chain.

Scene setup/state, input, typed action processing/application, regeneration replacement, body edits, frame edits, physical-record helpers, navigation, and test coverage now have distinct owners. Geometry is divided into sphere-mesh/LOD and orbit-path helpers. The per-frame chain evaluates frame positions and then body positions, updates body proxies/materials/LOD, updates orbit visuals and star lights, and only then advances navigation and camera presentation. `PresentationBody.local_orbit_bound` carries a presentation-derived bound between the position and orbit-visual passes; authoritative universe records and their units remain unchanged.

Appearance generation is separated into lighting/material setup, gas-giant traits, color palette helpers, cloud-wind timing, seed/random helpers, surface palette selection, feature placement, and final surface appearance assembly. Existing version values, seed salts, random stream use, and iteration order were retained while moving the code.

All Phase 4 Rust files are below 500 lines. The largest scene files are `appearance/gas_giant.rs` (340 lines), `navigation.rs` (278), `body_positions.rs` (272), `action_application.rs` and `appearance/lighting.rs` (227 each), and `geometry/sphere_mesh.rs` (218). They retain cohesive generation, navigation, body-position, action-dispatch, lighting, or mesh responsibilities; smaller adjacent stages are split into separate files where that creates a clear ownership boundary. No scene source file exceeds 500 lines.

Verification completed for this phase:

- `cargo fmt --all --check`, `cargo check`, `cargo check --features dev-control`, and `git diff --check` passed.
- `cargo test --no-fail-fast` and `cargo test --features dev-control --no-fail-fast` each ran 22 unit tests: 20 passed, including the same focused-pan regression and headless-scene missing-`SandboxClock` failures already recorded in Phase 0. Each run also executed `tests/universe_generation.rs`: 7 of 8 integration tests passed; `invalid_or_unbounded_configurations_are_rejected_without_sampling_loops` failed its expected error assertion in untouched universe-generation code. This integration failure was exposed by the full test invocation in Phase 4 and was not introduced by the scene refactor.
- `cargo clippy --all-targets --all-features` exited successfully with warnings. The warnings include existing findings in the typed `GameAction` enum and generation/model code, plus style findings in the moved scene implementation; no lint is configured as a deny-level failure.
- The source-size review found no Rust file under `src/` above 500 lines. `git diff --check` reported no whitespace errors.

Phase 4 did not change dependencies, public scene-plugin paths, action protocol, authoritative world data, persistent formats, or game-design scope. No graphical run or visual review was performed. Phase 5 closeout remains pending.

### Phase 5: Closeout

1. Review every new module for single responsibility, bounded size, appropriate visibility, and tests located with their owning behavior.
2. Search for stale paths, redundant re-exports, duplicate implementations, and now-unused helpers.
3. Recount all Rust files under `src/`; every file must be at or below 500 lines. Explain any intentional module above roughly 200 lines in the review summary.
4. Run the configured formatting, build, test, and lint checks. Include `dev-control` compilation/tests where configured. Do not claim graphical behavior was checked unless the game was run and visually reviewed.
5. Summarize moved responsibilities, commands/results, any limitations, and the remaining next step. Do not change `DESIGN.md` as part of this structural work.

## Verification and acceptance criteria

The refactor is ready for review when all of the following hold:

- No Rust source file under `src/` exceeds 500 lines, including test and generated source files.
- Files around or above 200 lines each have a clear responsibility; intentional cohesion is explained rather than fragmented mechanically.
- Module roots remain small facades/composition points rather than new implementation dumps.
- Existing public re-exports and CLI entry points continue to compile without caller changes unless a separate API change was approved.
- Fixed-seed generation continues to yield the same canonical output and IDs for the same generator version/configuration.
- Orbital, scale mapping, action validation, regeneration, camera transition, picking, and inspection behavior remain unchanged.
- Ordinary input, offline scenarios, and live commands still use the shared typed action implementation.
- `dev-control`-gated code remains excluded from non-feature builds and compiles when enabled.
- No new dependency, unsafe code, persistent format, or milestone scope was introduced.

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| Refactoring can accidentally change generated output | Preserve RNG stage names, seed derivation, ordering, and deterministic fixtures; compare against the pre-refactor baseline. |
| Splitting Bevy systems can change schedule order or query behavior | Move in small steps; preserve ordering explicitly and prefer helper extraction before introducing separate scheduled systems when ordering is unclear. |
| Narrow helpers can create excessive visibility or cross-module coupling | Keep APIs private by default and expose only what sibling modules need. Reconsider a boundary if many internals must become public. |
| A split can become line-count-driven fragmentation | Keep cohesive modules above 200 when justified; use domain ownership rather than equal-sized files. The 500-line ceiling remains mandatory. |
| Presentation/domain boundaries can blur during moves | Keep authoritative records and generation in `universe`; keep render proxies, display mapping, shader/material parameters, and camera presentation in `presentation`. |
| Broad all-at-once refactoring can hide regressions | Complete one phase at a time, preserve a compiling state, and report verification at each review gate. |

## Non-goals

- No change to the game design, M1 acceptance criteria, or milestone sequence.
- No new rendering architecture, ECS abstraction, plugin framework, or dependency.
- No changes to generation algorithms, physical constants, units, IDs, serialized schemas, or world data.
- No new actions or bypass around existing action validation/application.
- No performance claims or optimization work; the refactor is for ownership and maintainability, not measured speed gains.
- No GUI, capture, or screenshot work unless later implementation needs visual verification.

## Execution record

### Phase 0 baseline — 2026-11-30

- The working tree was clean before the refactor began.
- Toolchain: Rust `1.100.0`, Cargo `1.100.0`; `rust-toolchain.toml` pins Rust `1.100.0`. `Cargo.toml` pins Bevy `0.20.1`, and `Cargo.lock` is present.
- Public facade: `lib.rs` exports `presentation` and `universe`. `universe/mod.rs` re-exports the current model types, generation entry points, orbit evaluators, summary formatter, ECS installation, and sandbox clock. `presentation/mod.rs` re-exports `DisplayScale`, `ScaleMode`, and `SystemScenePlugin`; the HTTP control installer remains gated by `dev-control`.
- Baseline `cargo fmt --check` passed and baseline `cargo check` passed.
- Baseline `cargo test` ran 22 tests: 20 passed and 2 failed. The failures were `presentation::navigation::tests::focused_pan_uses_camera_displacement_not_absolute_position_as_correction` (the target-delta assertion) and `presentation::scene::tests::navigation_systems_run_in_a_headless_world` (the headless world lacks the required `SandboxClock` resource). Both failures reproduced unchanged after Phase 1.
- Existing navigation tests cover camera pose/pan/zoom, focus transitions and interruption, focus return/retargeting, picking/tolerance, and missing-target behavior. No dedicated action-module unit tests were found; the current architecture routes ordinary input and remote commands through queued `GameAction` values and the scene action processor.
- Captured the default canonical summary for system ID `1`, seed `42`, generator version `6`, using `cargo run --quiet --bin system_summary -- --seed 42 --system-id 1`. The output is preserved in [`refactor-baselines/system-summary-seed-42.txt`](refactor-baselines/system-summary-seed-42.txt) for comparison before generation code is moved.

### Phase 1 model split — complete

Replaced `universe/model.rs` with `universe/model/` modules for shared constants, identity, celestial records, generated output, and generation configuration. Generation configuration is separated into config types, resolution, profile tendencies, and validation. `universe/mod.rs` was left unchanged; the model facade re-exports the same types and constants so existing callers retain their paths. No serialized data fields, derive attributes, validation rules, numeric constants, or wire representations were intentionally changed; only internal helper visibility was widened where sibling modules need access.

| New model source file | Lines after formatting |
|---|---:|
| `model/celestial.rs` | 166 |
| `model/constants.rs` | 28 |
| `model/generated.rs` | 15 |
| `model/identity.rs` | 170 |
| `model/generation/config.rs` | 247 |
| `model/generation/resolve.rs` | 300 |
| `model/generation/profiles.rs` | 155 |
| `model/generation/validation.rs` | 113 |
| Module facades (`model/mod.rs`, `model/generation/mod.rs`) | 23 combined |

Verification after Phase 1:

- `cargo fmt --check` passed.
- `cargo check` passed.
- `cargo check --features dev-control` passed.
- `cargo clippy --all-targets --all-features` completed successfully with warnings. These include suggestions in untouched files and a `derivable_impls` suggestion for the moved `GenerationConfig` default implementation; no behavior/style cleanup was bundled into this structural change.
- The default seed-42 system summary exactly matched the Phase 0 fixture.
- `cargo test` again ran 22 tests: 20 passed and the same two baseline failures described above failed. No new test failure appeared.

At the Phase 1 review gate, Phases 2–5 remained pending. The other oversized files listed in the baseline snapshot had not yet been reorganized.
