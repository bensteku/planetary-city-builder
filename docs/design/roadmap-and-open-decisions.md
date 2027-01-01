# Roadmap and open decisions

## 10. Milestone roadmap

The following ordering is agreed. These are visible capability gates, not time estimates. Each milestone should leave a working demonstrable build; update this document when an approved architectural decision changes the roadmap.

| Milestone | Deliverable | Completion gate |
|---|---|---|
| **M1 — Stellar system sandbox (closed)** | Seeded, editable single-system sandbox with up to three ordinary stars, compact-object centers, procedural bodies, moons and rings, system navigation, provisional habitability and starfield views | Closed; see the [M1 final report](../milestones/M1-final.md) |
| **M2 — Interstellar state and navigation (closed)** | Deterministic global system population, selectable interstellar representations, and owner-accepted system navigation and transitions. | Closed; see the [M2 final brief](../milestones/M2-final.md), which consolidates the delivered M2.1–M2.5 scope. |
| **M3 — Barren planetary surface** | Descent onto arbitrary solid-body locations, deterministic multiscale terrain, streaming, stable surface addressing; initial promoted-region editing spike | Surface agrees with orbital geography; leave and revisit without changes; terrain edits persist; bounded memory during traversal |
| **M4 — Atmospheric planets** | Physics-guided atmospheric parameters and convincing orbital rendering | Distinct, plausible atmospheric appearances; no full real-time atmospheric simulation required |
| **M5 — Habitable world generation** | Continental geography, water, climate, winds/biomes and related global generation | Varied, coherent, repeatable habitable worlds; large-scale features remain consistent across representations |
| **M6 — Atmospheric surface transitions** | Extend descent through atmosphere and clouds; vegetation and local environmental/weather effects as needed | Smooth-looking orbit-to-surface transitions on atmospheric and habitable worlds |
| **M7 — City-building foundations** | Spatial model and surface renderer prepared for roads, networks, zoning, objects, terrain adaptation and dense persistent geometry | Placeholder infrastructure and objects can be placed, streamed and recovered; coordinate and edit contracts withstand stress tests |

## M2 closeout

The M2.1–M2.4 implementation and the intended M2.5 end-to-end outcomes are covered by the accepted integrated experience. Detailed milestone specifications and interim closeouts have been consolidated into the [M2 final brief](../milestones/M2-final.md), which records the durable architecture, accepted experience, validation evidence, and remaining measured limits.

**DECIDED — generated data and reconstruction for M2.** Rebuild global state from a world seed and generation settings, and keep complete generated properties for every catalogued system in the runtime global state. Keep detailed render scenes limited to the active/approaching system and an optional small measured cache. Do not introduce whole-game save/load until reconstruction becomes too slow as generation features grow, or player changes make generated state insufficient to reconstruct the world. M2 establishes deterministic reconstruction, not save/load behavior.

**DECIDED — independent coordinate frames.** System-local physical coordinates and global/interstellar system coordinates remain independent. Pass the current system's global position and orientation into its local starfield view so it draws the correct background. Transitions preserve screen-space continuity; they do not depend on a physical transform between the two frames.

**DECIDED — system-view navigation scope.** M2 covers system and interstellar views. A locked target prevents switching directly to another system midway through an approach; return to interstellar view before selecting a new target. The galaxy view is deferred until the interstellar view is established. Global generation still records the playable region's Earth-relative placement and spherical exclusion area for that later locator.

Scriptability is cross-cutting, not a separate gameplay milestone. M1 established shared navigation, generation, editing, simulation and inspection contracts. Extend the same action contract as global system management, travel and later construction features are implemented. Every supported player-level action and state query must be available through the appropriate game controls, offline scenarios and live development channel.

M3 may be split into smaller landing, streaming and persistence experiments. M7 is groundwork, not full Cities: Skylines-style gameplay. After these, define a separate playable colony slice with a small resource chain, zoning and infrastructure, then test a second settlement and timed trade. No commitment to a particular later milestone order yet.

## 13. Principal risks and open decisions

| Risk / decision | Why it matters | When to address |
|---|---|---|
| Bevy API churn and ecosystem maturity | Version mismatches and upgrades can derail AI-generated code; some advanced rendering functionality may require custom work | Evaluate engine and toolchain upgrades separately |
| Synchronous global reconstruction | A maximum-size default-settings rebuild produced a 16.55-second frame on the recorded release profile | Revisit before making large catalogs routine or raising current limits; see the [M2 final brief](../milestones/M2-final.md#bounds-performance-evidence-and-limits) |
| Maximum-population marker rendering | Corrected central-object markers were profiled at the 32-system development default, not at the 1,024-system hard maximum | Measure before relying on maximum-population renderer costs |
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

