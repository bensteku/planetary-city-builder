# Repository guidance for Codex

## Project context

Read `DESIGN.md` before starting substantive work. It is the project owner's agreed game-design and preliminary technical specification, including the milestone sequence, open decisions, and acceptance criteria. Follow any more specific owner-approved task or repository instructions. The initial authorized milestone is M1, beginning with M1.0 (engine smoke test); do not infer permission to implement every later step from the roadmap.

## Architectural invariants

- Rust + Bevy, ECS-first and data-oriented. Use existing engine facilities first; customize only for a concrete requirement or measured limitation.
- Separate authoritative world data from presentation. Stable domain IDs, explicit physical units, seeded/versioned generation, and simulation time independent of frame time.
- Statistical simulation by default; selectively track long-distance services where identity and timing matter. No authoritative local traffic/citizen agents or per-unit goods entities.
- Keep headless domain logic testable without a GPU. Use specialized numerical/graph/spatial structures when ECS is not the right data layout. Avoid speculative architecture and unnecessary engine abstractions.
- Design for bounded memory and work, parallel processing where beneficial, and spatial/temporal abstraction. Profile before claiming performance gains. Prefer safe Rust; justify and obtain approval for `unsafe`, engine forks or major dependencies.

## Working agreement

1. Inspect existing files and versions first. Use official version-matched documentation and examples. Pin Rust/Bevy, commit the application lockfile, and do not upgrade dependencies casually.
2. For nontrivial work, present a short plan with scope, approach, trade-offs and verification. Discuss material changes to the design, persistent formats, dependency choices or milestone scope with the owner before proceeding. Ordinary implementation decisions within approved scope need no separate permission.
3. Make small, reviewable changes. Avoid future-feature scaffolding, unrelated refactors, unless explicitly asked for.
4. Avoid excessive allocations/copies in hot paths and unnecessary synchronization. In case you do use them, surface them to the owner for discussion and approval.
5. Document important invariants and assumptions, and surface them to the owner.
6. Preserve existing user changes. Ask when in doubt and one of your changes clashes with a user change.
7. Run relevant checks (`cargo fmt --check`, `cargo check`, `cargo test`, `cargo clippy` as configured) and release-mode performance checks when meaningful. Use deterministic fixtures and numerical invariant tests. Never claim tests or visual checks were run if they were not. If headless, report that limitation and supply local verification steps.
8. Report changed files, test commands/results, performance evidence if available, remaining risks and the next proposed step. Stop at the agreed review gate. Record material decisions in lightweight milestone notes or ADRs; change `DESIGN.md` only with owner agreement.
9. GUI launches and snapshots use a per-check review gate. Complete independent headless work first. If a GUI run or snapshot is needed, do not start it in that turn. End the turn with an explicit proposal for exactly one GUI-related check, stating its objective, expected window/state, snapshot plan and any user accommodations. Wait for the user's direct reply. An asynchronous input tool being accepted or submitted, or elapsed time, is not approval. At the beginning of the next turn after approval, perform exactly that one GUI-related check and no additional GUI launch or snapshot that turn. If another visual check is needed, return to headless work and propose it in a later turn. Never start GUI-enabled code without the user's approval.
