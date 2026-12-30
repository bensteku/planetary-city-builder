# Roadmap and open decisions

## 10. Milestone roadmap

The following ordering is agreed. These are visible capability gates, not time estimates. Each milestone should leave a working demonstrable build; update this document when an approved architectural decision changes the roadmap.

| Milestone | Deliverable | Completion gate |
|---|---|---|
| **M1 — Stellar system sandbox (closed)** | Seeded, editable single-system sandbox with up to three ordinary stars, compact-object centers, procedural bodies, moons and rings, system navigation, provisional habitability and starfield views | Closed; see the [M1 final report](../milestones/M1-final.md) |
| **M2 — Interstellar state and navigation** | A global state owns complete generated system records, with stable identities and independent global/interstellar localizations. Add interstellar system markers and continuous-looking zoom between system and interstellar views. | Select and navigate among generated systems while preserving identity and global location; layouts reproduce from the same world seed and settings |
| **M3 — Barren planetary surface** | Descent onto arbitrary solid-body locations, deterministic multiscale terrain, streaming, stable surface addressing; initial promoted-region editing spike | Surface agrees with orbital geography; leave and revisit without changes; terrain edits persist; bounded memory during traversal |
| **M4 — Atmospheric planets** | Physics-guided atmospheric parameters and convincing orbital rendering | Distinct, plausible atmospheric appearances; no full real-time atmospheric simulation required |
| **M5 — Habitable world generation** | Continental geography, water, climate, winds/biomes and related global generation | Varied, coherent, repeatable habitable worlds; large-scale features remain consistent across representations |
| **M6 — Atmospheric surface transitions** | Extend descent through atmosphere and clouds; vegetation and local environmental/weather effects as needed | Smooth-looking orbit-to-surface transitions on atmospheric and habitable worlds |
| **M7 — City-building foundations** | Spatial model and surface renderer prepared for roads, networks, zoning, objects, terrain adaptation and dense persistent geometry | Placeholder infrastructure and objects can be placed, streamed and recovered; coordinate and edit contracts withstand stress tests |

### M2 broad sequence

These are M2 planning gates, not detailed implementation specifications. M2.1 records the agreed ownership and localization framework; use later sub-milestone documents for concrete implementation and verification plans.

| Sub-milestone | Objective | Completion gate |
|---|---|---|
| **M2.1 — Global universe state and system localization** ([spec](../milestones/M2.1-global-universe-state-and-system-localization.md)) | Make global state the authoritative owner of complete generated system records. Give each system stable identity, independent global position and orientation; feed its localization to the local starfield view. | Headless multi-system fixtures reproduce system data and placements from seed/settings; global placement does not alter local orbital data, and the active system's localization reaches the starfield view. |
| **M2.2 — Deterministic global system population** ([spec](../milestones/M2.2-deterministic-global-system-population.md)) | Rebuild a bounded set of systems from a world seed and global settings. Use independent seed domains and stable identities so generation order does not perturb unrelated systems. | Same seed and settings reproduce identities and locations; reordering generation leaves unrelated systems unchanged; generation and stored state remain bounded. |
| **M2.3 — Interstellar system markers** ([spec](../milestones/M2.3-interstellar-system-markers.md)) | Render marker centers through the same central-object appearance path as system view. Compress multi-center systems or use a deterministic dominant representative. Mark a selection in the UI layer and immediately install it when returning with `M`. | Markers follow global locations and selection leads to the chosen stable system identity; synthetic sources and fixtures cannot become destinations. |
| **M2.4 — System navigation and transitions** ([spec](../milestones/M2.4-system-navigation-and-transitions.md); [closeout](../milestones/M2.4-final.md)) | Implement continuous approach/exit navigation around the selected-system handoff, lock the target system during travel, and reveal additional bodies as the system view becomes legible. | Implementation closeout is recorded. Rendered transition continuity remains open and is assigned to a separate fix session; M2.5 retains broader end-to-end acceptance. |
| **M2.5 — Interstellar/system end-to-end acceptance** | Connect the interstellar and system presentations and verify navigation, deterministic reconstruction, global-clock orbital evaluation and representative release costs. | The player can enter and leave generated systems without losing identity, global placement or current-time orbital state; generation and scene costs are recorded. |

**DECIDED — generated data and reconstruction for M2.** Rebuild global state from a world seed and generation settings, and keep complete generated properties for every catalogued system in the runtime global state. Keep detailed render scenes limited to the active/approaching system and an optional small measured cache. Do not introduce whole-game save/load until reconstruction becomes too slow as generation features grow, or player changes make generated state insufficient to reconstruct the world. M2 establishes deterministic reconstruction, not save/load behavior.

**DECIDED — independent coordinate frames.** System-local physical coordinates and global/interstellar system coordinates remain independent. Pass the current system's global position and orientation into its local starfield view so it draws the correct background. Transitions preserve screen-space continuity; they do not depend on a physical transform between the two frames.

**DECIDED — system-view navigation scope.** M2 covers system and interstellar views. A locked target prevents switching directly to another system midway through an approach; return to interstellar view before selecting a new target. The galaxy view is deferred until the interstellar view is established. Global generation still records the playable region's Earth-relative placement and spherical exclusion area for that later locator.

Scriptability is cross-cutting, not a separate gameplay milestone. M1 established shared navigation, generation, editing, simulation and inspection contracts. Extend the same action contract as global system management, travel and later construction features are implemented. Every supported player-level action and state query must be available through the appropriate game controls, offline scenarios and live development channel.

M3 may be split into smaller landing, streaming and persistence experiments. M7 is groundwork, not full Cities: Skylines-style gameplay. After these, define a separate playable colony slice with a small resource chain, zoning and infrastructure, then test a second settlement and timed trade. No commitment to a particular later milestone order yet.

## 13. Principal risks and open decisions

| Risk / decision | Why it matters | When to address |
|---|---|---|
| Bevy API churn and ecosystem maturity | Version mismatches and upgrades can derail AI-generated code; some advanced rendering functionality may require custom work | Evaluate engine and toolchain upgrades separately |
| Interstellar ownership and localization | Global state owns complete generated records while local physical and global/interstellar coordinates remain independent | M2.1 |
| Interstellar glyph and scene cost | Reusing system-view central-body appearances needs bounded rendering work and readable multi-body compositions | Tune and measure during M2.3–M2.4 |
| System/interstellar handoff | Separate coordinate frames require explicit screen-space continuity and a stable locked target during approach | M2.4 |
| Cross-scale numerical precision | System rendering has camera-relative precision handling; geographic addressing and construction frames remain open | M3 |
| Deterministic global/local terrain | Visual continuity, reproducibility, saves and edit compatibility | M3, before constructing cities |
| Promotion and boundary smoothing | Edge discontinuities, expansion and deformation under existing buildings | M3 prototype; before M7 construction |
| Planetary-scale geometry and streaming | Generation/upload latency and memory pressure | M3; repeat at M6/M7 |
| Habitable geography and hydrology | Complex global dependencies, risk of indefinite realism work | M5; prioritize coherent visible outcomes |
| Procedural parcels and freeform roads | Irregular lots, topology, slopes and large network costs | M7 onward |
| Aggregate network assignment and temporal logistics | Can be expensive even without individual agents; conservation and scheduling correctness | Future economic vertical slice |
| GPU cost of visually unique cities | Procedural meshes/materials, shadows, visibility and uploads | M7 synthetic benchmark; specialize as needed |
| Hardware targets, world scale, editable chunk size/resolution | Establish realistic budgets; do not hardcode guesses | Terrain budget M3 |
| Game time, orbital transport realism, sponsor system, economy and progression | Important gameplay design but not needed for the first visual prototype | Later design work |

If a requirement turns out to be impractical, discuss the trade-off with the owner. Preserve the experience rather than a particular implementation. For example, if true seamless planetary panning fails, restrict travel or mask transitions before abandoning the ability to explore and settle varied locations.

