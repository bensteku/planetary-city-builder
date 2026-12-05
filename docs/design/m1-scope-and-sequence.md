# M1 scope and sequence

## 11. M1: Minimum demo definition

### 11.1 Player-facing result

Launch a desktop application into a visually pleasing stellar-system view. See a star, several distinct planets and at least one moon, recognizable orbits, and a dark space background. Inspect the system, select a celestial body and transition to an orbital close-up inspired by Mass Effect. Return to system view. Configure, inspect and edit generated physical properties through the developer sandbox; regenerate systems with an explicit seed and generation parameters. The scene should run smoothly and remain responsive through repeated regeneration and camera transitions.

The demo is a developer sandbox, not the final game UI. Use simple original procedural visuals and modest controls. The aesthetic should already communicate convincing planetary scale, material differences, lighting and spatial relationships; scientific accuracy beyond the agreed approximation is not required.

### 11.2 In scope

- Seeded generation of single-star, multi-star and multi-moon systems, including hierarchical orbital frames for dependent stars; stable IDs and deterministic analytic orbital evaluation.
- Editable, inspectable physical values for stars, planets and moons, including mass, radius, stellar luminosity, orbital elements, spin pole, signed rotation rate and rotation phase. Realistic profiles and blends guide generation but do not prohibit unusual representable values.
- Generation settings for profile weights/blends and supported parameter ranges, plus explicit overrides; seeded reproducibility and validation of structural/numerical invariants.
- Procedural rocky surface coloration/craters or texture cues, and gas-giant banding; consistent material response and directional stellar illumination.
- System navigation, body selection, focus/close-up, zoom-out/back transition; readable orbit lines, optional labels and inspection metadata.
- Regeneration controls (at minimum a seed field and regenerate action; other controls may start as config-file or debug UI settings).
- Baseline diagnostics, correctness tests and repeatable performance observations.

### 11.3 Out of scope

No galaxy map (M2), no landing or spherical terrain streaming (M3), no realistic atmosphere or habitable terrain (M4–M6), no target share of habitable worlds or habitability classification in M1, no city simulation, trade, economy, roads, terraforming, spacecraft control, advanced orbital transfers, multiplayer, runtime N-body simulation or general-purpose physics. A sphere with a procedural surface material is sufficient for M1; do not pretend it establishes the terrain solution for M3. No mandatory custom render graph, GPU compute pipeline, engine fork or asset marketplace dependency.

## 12. M1: Broad implementation sequence for Codex

The steps below are intentionally small and independently reviewable. Codex should plan the currently authorized step, implement only that step, test it, show evidence, and stop at the review gate. Later tasks inform choices but are not authorization to implement them. Prototype choices must be identified as such.

### M1.0 — Repository and engine smoke test

**Objective:** Establish a reproducible Bevy/Rust baseline before building game systems.

- Inspect the repository and any existing instructions. Identify actual OS, Rust toolchain, graphics availability and constraints. If the repository already contains code, adapt rather than replace it.
- Select and pin a compatible stable Rust/Bevy combination. Prefer the current stable release after verifying its API and platform support. Record exact versions and rationale; use official documentation matching the selected version.
- Create the minimal Cargo application, app composition and a simple 3D scene (sphere, light and camera). Keep the smoke test disposable. Document build/run commands and any required platform dependencies.
- Establish `cargo fmt`, `cargo check`, `cargo test` and `cargo clippy` as appropriate; set up a release-mode run and basic diagnostic output. If the environment is headless, test compilation and CPU logic there and ask the project owner to run the graphical smoke test locally.

**Acceptance:** Reproducible build; a graphical sphere scene is demonstrated on a suitable PC or explicitly marked unverified with instructions to test; no unnecessary architecture or dependencies. Report exact toolchain, commands/results and known blockers.

### M1.1 — Deterministic system model and generation

**Objective:** Define a minimal authoritative celestial model independent of visual objects.

- Choose stable identifiers, generation configuration, body types, physical parameters, parent relations and a seed-derivation strategy. Store physical units explicitly (SI or a clearly documented canonical unit system).
- Implement small deterministic generation routines as testable functions; integrate generated body records into ECS. Start with one primary star and planets, then include moons. Derive random streams independently for each body or generation stage. No need for a galaxy-wide registry implementation yet.
- For the initial realistic profile, generate plausible orbital ranges, bounded nonzero eccentricities and sensible radius/mass/period bounds. Treat spacing rules as generation policy, not universal validity rules; validate malformed or runtime-unsafe input and avoid infinite rejection loops. Use simple bounded algorithms. Allow known test fixtures and explicit seed input.
- Add a headless generation entry point or tests that require no window/GPU. Produce a readable system summary for diagnosis; this need not be a full save format.

**Acceptance:** Same seed/config/version yields the same ordered canonical body data and IDs across repeated runs in the supported build; a different seed changes the result; bodies respect declared bounds and parent relationships. Test zero/edge/extreme settings where supported. Present generation output for owner review.

### M1.2 — Orbits, time and system rendering

**Objective:** Turn the authoritative model into a legible stellar-system scene.

- Define sandbox time and an analytic Keplerian ellipse evaluator. Solve orbital phase from mean anomaly and evaluate positions analytically; do not integrate trajectories incrementally per frame or add N-body forces. Test units, periapsis/apoapsis, phase, period, parent-relative moon positions and repeatability.
- Establish a documented mapping from physical parameters to display positions/radii. True stellar distances and visible body sizes are difficult to combine; an exaggerated strategic view is acceptable. In the fully zoomed-out adaptive view, compress orbital radii sublinearly while preserving more visible separation between inner and distant planets than a strongly logarithmic map. Keep model values unchanged. Orbit paths and rendered body positions must agree in display space.
- Spawn Bevy render proxies with reusable sphere geometry and materials, star representation, orbit lines and optional labels. Keep proxy lifetimes separate from domain IDs. Distinguish actual physical data in inspection text from presentation exaggerations.
- Use camera-relative or domain-local coordinates as needed; do not build a universal precision framework in this step. Avoid unbounded far/near clipping ranges; investigate depth artifacts if they occur.

**Acceptance:** A visually understandable system with stable moving bodies and moons; deterministic positions for a given game time; no major jitter or clipping within the tested camera range. A user can perceive orbital relationships. Physical data stays unchanged when display scale changes.

### M1.3 — Selection and planet close-up navigation

**Objective:** Reproduce the basic Mass Effect-like interaction before investing in planetary shaders.

- Provide system camera pan/orbit and zoom as appropriate, body selection and a clear way to return from a close-up. Define explicit camera/navigation states (e.g. overview, focusing, body view, returning), with cancel or safe retarget behavior.
- Represent these navigation actions in the shared command interface. Route normal input, offline scenarios and live development commands through the same navigation implementation. Include state queries sufficient to verify targets, scale mode, transitions and selected stable IDs.
- Animate focus and distance in a stable target-relative frame. At close range, use appropriate local scale, near/far settings and lighting. Swap or blend representations if useful; true continuous geometry is not required.
- Ensure input, time changes, rapid selection, regeneration and transition interruption cannot leave invalid references or a stuck camera. Keep UI simple and developer-friendly.

**Acceptance:** Select at least a rocky planet, gas giant and moon, obtain a readable orbital close-up, then return to overview. Repeated and interrupted transitions work without persistent jitter or target loss. A scripted scenario can reproduce the same navigation sequence through the shared command implementation and produce inspectable state plus a rendered capture. Review the feel and framing with the owner; don't assume a numerical test settles visual quality.

### M1.4 — Editable physical system model and generation sandbox

**Objective:** Make generated systems richly configurable, inspectable and reproducible, and expose typed editing of their physical parameters before procedural appearance depends on those parameters.

- Extend the authoritative model to support multiple stars and moons, including hierarchical systems such as a close binary with a more distant third star. Each two-child orbital frame stores their relative Keplerian orbit and derives the children’s offsets around its barycenter from their masses; frames can nest, with an inner pair’s total mass used at the outer level. Moons and ordinary planets may orbit a body or a barycenter frame. These frames are structural nodes and need not render as bodies. Compose parent-relative analytic Keplerian motion through the hierarchy. This is a generated orbital model, not runtime N-body physics.
- Define the initial editable physical parameter set: body mass and radius; for stars, luminosity; for every celestial body, spin-pole orientation, signed angular speed and phase at the simulation epoch; and for each orbit, semimajor axis, eccentricity, orientation, mean anomaly at epoch and mean motion (with period derived from it). Use explicit system-reference-frame conventions; document orbital units (SI for distances/masses and radians for angles), spin phase in radians and angular speed in radians per second, and distinguish authored values from derived values. Realistic profiles may derive mean motion from masses and semimajor axis; an explicit override can retain an intentionally nonphysical rate. When a source value changes, recompute dependent values unless the user has explicitly overridden them. Runtime evaluates positions and orientations analytically from simulation time.
- Add generation profiles as probabilistic tendencies built from parameter distributions and correlations. Include Solar-System-informed orbital ranges and stellar-sequence-informed mass/radius/luminosity combinations as realistic defaults. Blend profiles by combining their parameter distributions (interpolating numeric distribution parameters and categorical weights before sampling); do not average completed systems after generation. Random variation and explicit overrides may produce deliberately unusual systems. Do not encode profiles as mutually exclusive system classes or hard astrophysical boundaries.
- Expose profile weights/blends, generation ranges and per-property overrides through the developer sandbox. Support typed edits to generated values through the existing shared action/command path used by ordinary controls, offline scenarios and live development commands. Scripts must not mutate ECS/domain state through a separate bypass. A polished end-user editor is not required.
- Separate hard validation from plausibility guidance. Reject non-finite or structurally invalid data and values the runtime cannot represent safely (for example, invalid IDs/references, non-positive masses/radii or unsupported orbit parameters); report profile plausibility separately. Do not silently clamp a valid but unrealistic override merely because it violates a realistic profile. Keep generation bounded and deterministic, recording seed, normalized settings/profile weights, generator version and effective overrides in inspection output.
- Handle regeneration and edits without stale references or unbounded resource growth. Define selection/camera behavior when regeneration removes or changes the selected body. Collect regeneration latency and resource diagnostics here; defer renderer-specific performance profiling until M1.5 appearance is integrated.

**Acceptance:** Repeated generation with the same seed, normalized settings and generator version yields the same canonical body/orbit/spin data. Reference scenarios exercise a multi-moon system and a hierarchical multi-star system. Profile blends and explicit overrides can create outlier values without being silently rewritten; malformed or unsafe structure is rejected with useful diagnostics. Inspection exposes authored values, units, profile inputs and effective values. Scripted edits to luminosity, orbit and rotation use the same typed action path and are reflected in queried state; spin handles tilted axes, phase and retrograde rates consistently at fixed simulation times. No habitability quota or classification is introduced. Repeated regeneration remains bounded and leaves no stale domain references.

### M1.5 — Procedural planet appearance

**Objective:** Make bodies look credible and individually recognizable without advanced atmosphere, using the physical rotation model established in M1.4. A temporary render-only vertex-displacement prototype may supply visible relief for M1 close-ups; it is visual scaffolding, not the authoritative planetary surface.

- Use the shared sphere mesh with deterministic, body-local procedural shading. Rocky surfaces use regional albedo variation, multi-scale mottling and crater cues; icy moons may show subdued fracture patterns. A temporary vertex shader may displace the render proxy to prototype visible crater and terrain profiles; this geometry is not authoritative for collision, geography or gameplay and must be replaceable by M3 terrain. Gas-giant palettes control band visibility: most are low contrast (especially blue ice-giant palettes such as Neptune-like bodies), while a rare Jovian-like palette may show clearer but still soft bands. Distort cloud bands with low-cost noise and align them to the body's spin pole and rotation frame.
- Keep appearance seed-derived from the system seed and stable body ID, independently of the physical generation RNG. Use body-local coordinates rather than UV textures so the surface has no mapping seam. Keep appearance parameters stable across close-up and overview, and make visible rotation agree with analytic spin over sandbox time.
- Keep inverse-square stellar lighting physically correct in Physical scale mode. In Adaptive and Presentation modes, apply a bounded per-body presentation illumination gain derived from the physical versus displayed star distances, with a 1 AU reference floor, and fade it out with the orbital-scale blend; preserve the star direction and authored luminosity. Keep ambient fill configurable. The star may need a deliberately nonphysical emissive presentation for usability. Shared sphere geometry and assets are preferred over per-body geometry unless justified.
- Keep M3 geography expectations explicit: M1 shader displacement is temporary render-only prototyping, not an authoritative global heightfield. M3 terrain generation replaces it and owns future surface/collision data. Do not implement hydrology, erosion, volumetric clouds or atmospheric scattering now.
- Check regeneration/resource behavior with appearance parameters present. Current system-view performance has ample headroom, including on weaker systems, by owner observation. Do not require release frame-time/GPU profiling or optimization for M1.5; revisit only if a future change causes a noticeable slowdown. Record hardware, settings, seeds and scenarios if a specific performance issue is investigated.

**Acceptance:** Several deliberately chosen reference seeds show visibly distinct rocky and gas-giant bodies, with consistent reappearance on selection/regeneration. Chosen scenarios show body-local appearance aligned to different spin poles and visible rotation consistent with simulation time. The owner reviews screenshots or a local run for visual quality. Record appearance results, visual shortcomings and promising alternatives. Formal system-view GPU measurements are deferred while the owner-observed headroom remains; document reproducible frame-time spikes or resource growth if they arise. The M1 demo is documented and reproducible; automated correctness checks pass. Provide a concise backlog and recommendation for M2, not M2 implementation.

### Suggested first session

The original first-session task was M1.0, documented in [the M1.0 milestone record](../milestones/M1.0.md). For current work, follow the owner's active task and review gate. Do not restart completed setup work or infer authorization for later milestones from this historical sequence.

