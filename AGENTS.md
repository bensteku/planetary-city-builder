# Repository guidance for Codex

## Project context

`AGENTS.md` contains the always-on coding, architecture and collaboration rules for every task. Read [DESIGN.md](DESIGN.md) for the project vision and topic index, then read the design documents relevant to the code, behavior and active milestone being changed. Read more than one topic when work crosses subsystem boundaries; unrelated design topics are not required context. [The M1 final report](docs/milestones/M1-final.md) records the closed M1 state and its implementation map. The roadmap records future milestone intent; it does not authorize work beyond the owner's active task.

M1 is closed. Treat the owner's current task as the authorization for active work; a roadmap entry or future design specification does not authorize adjacent or later work.

## Architectural invariants

- Rust + Bevy, ECS-first and data-oriented. Use existing engine facilities first; customize only for a concrete requirement or measured limitation.
- Keep behavior and tuning data explicit and inspectable. Prefer data-driven definitions, settings and seeded/versioned generation where they improve reproducibility and iteration; avoid hard-coded feature rules and speculative frameworks.
- Separate authoritative world data from presentation. Use stable domain IDs, explicit physical units, seeded/versioned generation and simulation time independent of frame time.
- Any scaling factor applied to unit-bearing values must declare at its definition site the coordinate domain and input/output units it maps (for example, meters to display units, or display units per physical display unit). Keep unit conversions explicit before applying the factor; a factor defined per one unit must not be applied directly to values expressed in another unit, unless it has explicitly been tested and deemed fit for purpose there, too.
- Keep domain behavior headless-testable without a GPU where practical. Use specialized numerical, graph or spatial structures when ECS is not the right data layout.
- Statistical simulation is the default; selectively track long-distance services where identity and timing matter. Do not create authoritative local traffic/citizen agents or per-unit goods entities.
- Design for bounded memory and work, parallel processing where beneficial, and spatial/temporal abstraction. Performance is a foundational constraint: profile representative release workloads before claiming gains, avoid unnecessary hot-path allocations/copies/synchronization, and report measured costs and limits.
- Prefer safe Rust. Justify and obtain owner approval for `unsafe`, engine forks or major dependencies.

## Version markers

- The project owner must explicitly sanction and order any version bump for a game-owned version marker, including generated content, algorithms, data formats, presentation profiles, and command or debug protocols. Until the game approaches release or a stable beta candidate, their algorithms, procedures, tuning data, concrete content, and contracts may be freely edited under their existing version; do not bump versions automatically to preserve compatibility with in-development output.
- Keep the [versioned-content register](docs/versioned-content.md) aligned with the code and project-owned fixtures. Add newly versioned behavior or formats there and update it when the owner orders a version change. Rust, Bevy, dependency, and package release versions follow their own pinning and release policies.

## Feature actions, debug control and inspection

For every feature, expose every supported feature-level action and state manipulation, and every feature-level data/state query, through the shared typed action/query contract and the optional debug HTTP interface. This applies to new features as well as primary flows; do not leave supported operations or state accessible only through the in-game UI. Ordinary controls, offline scenarios and live commands must use the same validation and behavior. Do not provide script-only mutation paths.

The HTTP interface is opt-in, development-only and loopback-bound. Expose only the allowlisted `game.*` API; do not expose arbitrary code execution or generic ECS/resource mutation. Use the compact [command API index](docs/command-control.md) for request shapes and action names; read only the matching detail page under `docs/command-control/actions/` when changing an action, or the relevant feature guide when changing an inspection query. Follow the shared action design in [technical architecture](docs/design/technical-architecture.md).

Document every addition or change to a development keyboard toggle or shortcut in [the development key toggles reference](docs/dev-key-toggles.md) in the same change. Keep the listed key, conditions and effect aligned with the implementation.

## Module size and organization

- Organize Rust source into cohesive, domain- or functionality-based modules. Each file should have a clear responsibility; avoid arbitrary line shuffling, generic catch-all modules, oversized `mod.rs` files and giant functions.
- Around 200 lines, seriously consider whether a cohesive responsibility should move into its own module. This is a review point, not a mandatory split: a clear, cohesive module may remain larger.
- A Rust source file must not exceed 500 lines. When a file reaches that size, or planned feature work would take it past that size, stop feature work in that file and reorganize it into smaller cohesive modules before continuing. This applies to existing and new source files, including committed generated source.
- When working in a file that is already over 500 lines, reorganize it before adding feature code there. Keep module roots focused on declarations, re-exports and composition; put implementation and its tests with the module that owns the behavior, splitting test code into its own module when needed to keep files within the limit.
- Before and after substantive Rust changes, inspect the sizes of affected files. For files above roughly 200 lines, favor a natural split when it improves ownership and readability; do not split cohesive code solely to meet the 200-line guide.

## Working agreement

1. The project owner directs game-design and architectural choices. Act as an engineering collaborator, not an autonomous product designer: question weak assumptions, identify algorithmic and performance risks, and offer practical alternatives with trade-offs. Keep work reviewable by a software professional.
2. Inspect existing files, versions, local decisions and task scope before implementation. Use official, version-matched documentation and examples. Pin Rust/Bevy, commit the application lockfile and do not upgrade dependencies casually.
3. For nontrivial work, present a short plan covering scope, approach, trade-offs and verification. Identify significant unknowns, likely bottlenecks and acceptance criteria. Discuss material design changes, persistent formats, dependency choices, unsafe code, engine forks and cross-milestone work with the owner; routine implementation decisions within approved scope need no separate permission.
4. Make small, coherent changes using version-appropriate APIs. Avoid future-feature scaffolding and unrelated refactors unless explicitly requested. Preserve existing user changes; ask when a proposed change conflicts with them.
5. Avoid excessive allocations/copies in hot paths and unnecessary synchronization. Surface material performance trade-offs and document important invariants and assumptions.
6. Run every Cargo command with `-j1` (for example, `cargo -j1 check`). This does not apply for building the release binary via `cargo build --release`. Run relevant checks (`cargo -j1 fmt --check`, `cargo -j1 check`, `cargo -j1 test`, `cargo -j1 clippy` as configured) and release-mode performance checks when meaningful. Use deterministic fixtures and numerical invariant tests. Never claim tests or visual checks were run if they were not. If headless, report that limitation and provide local verification steps.
7. Summarize changed files, commands and results, performance evidence when available, remaining risks, and the next proposed step. Distinguish verified behavior from estimates and untested GPU/visual behavior. Stop at the agreed review gate.
8. Record material decisions in lightweight milestone notes or ADRs, including context, alternatives, decision, rationale, consequences and validation evidence where appropriate. Change `DESIGN.md` or the detailed design pages only with owner agreement; do not silently rewrite project intent or treat prototype behavior as a permanent contract.
9. Launching the game and inspecting its state through the data-query API are authorized development actions; they do not require capture permission. Before launching a GUI, give the owner a concise, nonblocking commentary notice describing the objective, expected state and any desktop accommodation that may help; do not wait for a reply. Use the shared game command implementation for scripted actions wherever it exists.
10. Game screenshots and other visual captures require the user's explicit authorization in the current turn. Permission expires at the end of that turn and must be renewed in a later turn. Without it, do not request, take or review a game screenshot, or use another screen-capture method. You may explain that a capture would help or ask the user to authorize one. When authorized, use only the game's automated `game.capture` feature; do not use desktop or browser screenshots.
11. Before any authorized game-capture setup or screenshot attempt, read `docs/capture-handbook.md` in full and follow its launch, RPC, lighting, camera-validation and framing procedures.
12. The executing agent, i.e. the agent reading this document, is explicitly encouraged to give advice, propose and critique design ideas, point out inconsistencies or weaknesses during discussion and design phases. However, once implementation has been ordered and started, the agreed-upon steps must be adhered too.
13. Do not run cargo tests unless explicitly asked to.

## Running with development control

To run the game with the live development HTTP interface enabled, use:

```powershell
cargo -j1 run --release --features dev-control -- --control-http
```

This enables the opt-in `game.*` RPCs listed in `docs/command-control.md`; action semantics are documented in the matching files under `docs/command-control/actions/`.

## Visible game launch from a Windows agent session

The Windows command shell used by Codex can run on a per-session desktop named like `CodexSandboxDesktop-*`, even when it reports the same Windows session ID as the signed-in user. A child started with `Start-Process -WindowStyle Normal` inherits that desktop. The game can appear in Task Manager, respond, and own a window handle while remaining invisible on the user's `WinSta0\Default` desktop; Task Manager cannot bring a window forward across desktops.

When an agent needs to open the game for the owner, launch the Cargo command above with `CreateProcessW` and `STARTUPINFO.lpDesktop = 'WinSta0\Default'`, `STARTF_USESHOWWINDOW`, and `SW_SHOWNORMAL`. Use the repository root as the working directory and do not pass `CREATE_NO_WINDOW`. In PowerShell, backslash is literal inside a single-quoted string, so the desktop name contains one backslash. Launch through Cargo rather than the release executable directly; a direct-executable attempt resolved shader assets under `target\release\assets` and logged them missing, while the repository's Cargo command loaded the game normally.

For verification, check that the game process is in the interactive session, has its expected window title/handle from the `WinSta0\Default` launch context, and that the development API responds when enabled. A later `Get-Process` query from the sandbox desktop can report a zero handle/title for that same correctly launched process because it cannot enumerate windows on the other desktop; this alone does not mean the window failed to open. A process ID, `Responding = True`, or a nonzero handle without confirming the target desktop does not establish that the owner can see the window.
