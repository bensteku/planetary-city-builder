# Repository guidance for Codex

## Project context

Read `DESIGN.md` before starting substantive work. It is the project owner's agreed game-design and preliminary technical specification, including the milestone sequence, open decisions, and acceptance criteria. Follow any more specific owner-approved task or repository instructions. The initial authorized milestone is M1, beginning with M1.0 (engine smoke test); do not infer permission to implement every later step from the roadmap.

## Architectural invariants

- Rust + Bevy, ECS-first and data-oriented. Use existing engine facilities first; customize only for a concrete requirement or measured limitation.
- Separate authoritative world data from presentation. Stable domain IDs, explicit physical units, seeded/versioned generation, and simulation time independent of frame time.
- Give each important player-level action one typed implementation shared by ordinary controls, offline scenarios and live development commands. Scripts must not bypass action validation/application; use stable domain IDs and provide state/results that scenarios can inspect.
- Statistical simulation by default; selectively track long-distance services where identity and timing matter. No authoritative local traffic/citizen agents or per-unit goods entities.
- Keep headless domain logic testable without a GPU. Use specialized numerical/graph/spatial structures when ECS is not the right data layout. Avoid speculative architecture and unnecessary engine abstractions.
- Design for bounded memory and work, parallel processing where beneficial, and spatial/temporal abstraction. Profile before claiming performance gains. Prefer safe Rust; justify and obtain approval for `unsafe`, engine forks or major dependencies.

## Module size and organization

- Organize Rust source into cohesive, domain- or functionality-based modules. Each file should have a clear responsibility; avoid arbitrary line shuffling, generic catch-all modules, oversized `mod.rs` files, and giant functions.
- Around 200 lines, seriously consider whether a cohesive responsibility should move into its own module. This is a review point, not a mandatory split: a clear, cohesive module may remain larger.
- A Rust source file must not exceed 500 lines. When a file reaches that size, or planned feature work would take it past that size, stop feature work in that file and reorganize it into smaller cohesive modules before continuing. This applies to existing and new source files, including committed generated source.
- When working in a file that is already over 500 lines, reorganize it before adding feature code there. Keep module roots focused on declarations, re-exports, and composition; put implementation and its tests with the module that owns the behavior, splitting test code into its own module when needed to keep files within the limit.
- Before and after substantive Rust changes, inspect the sizes of affected files. For files above roughly 200 lines, favor a natural split when it improves ownership and readability; do not split cohesive code solely to meet the 200-line guide.

## Working agreement

1. Inspect existing files and versions first. Use official version-matched documentation and examples. Pin Rust/Bevy, commit the application lockfile, and do not upgrade dependencies casually.
2. For nontrivial work, present a short plan with scope, approach, trade-offs and verification. Discuss material changes to the design, persistent formats, dependency choices or milestone scope with the owner before proceeding. Ordinary implementation decisions within approved scope need no separate permission.
3. Make small, reviewable changes. Avoid future-feature scaffolding, unrelated refactors, unless explicitly asked for.
4. Avoid excessive allocations/copies in hot paths and unnecessary synchronization. In case you do use them, surface them to the owner for discussion and approval.
5. Document important invariants and assumptions, and surface them to the owner.
6. Preserve existing user changes. Ask when in doubt and one of your changes clashes with a user change.
7. Run relevant checks (`cargo fmt --check`, `cargo check`, `cargo test`, `cargo clippy` as configured) and release-mode performance checks when meaningful. Use deterministic fixtures and numerical invariant tests. Never claim tests or visual checks were run if they were not. If headless, report that limitation and supply local verification steps.
8. Report changed files, test commands/results, performance evidence if available, remaining risks and the next proposed step. Stop at the agreed review gate. Record material decisions in lightweight milestone notes or ADRs; change `DESIGN.md` only with owner agreement.
9. GUI launches, in-game interaction and screenshots are authorized development actions. Use them autonomously when they help implementation or visual verification; no per-run approval or one-check limit applies. Before launching a GUI, give the owner a concise, nonblocking commentary notice describing the objective, expected state and any desktop accommodation that may help. Do not wait for a reply before proceeding. Use the shared game command implementation for scripted actions wherever it exists; do not use a test-only mutation path that bypasses ordinary action handling.
10. Before any game-capture setup or screenshot attempt, read `docs/capture-handbook.md` in full and follow its launch, RPC, lighting, camera-validation and framing procedures.

## Miscaleneous

1. To run the game with the live-scripting toolset enabled, call it as "cargo run --release --features dev-control -- --control-http", which allows you to send HTTP requests with the defined RPCs to manipulate the game state.
