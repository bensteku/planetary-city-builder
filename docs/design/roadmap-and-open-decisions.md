# Roadmap and open decisions

## 10. Milestone roadmap

The following ordering is agreed. These are visible capability gates, not time estimates. Each milestone should leave a working demonstrable build; update this document when an approved architectural decision changes the roadmap.

| Milestone | Deliverable | Completion gate |
|---|---|---|
| **M1 — Stellar system sandbox (closed)** | Seeded, editable single-system sandbox with up to three ordinary stars, compact-object centers, procedural bodies, moons and rings, system navigation, provisional habitability and starfield views | Closed; see the [M1 final report](../milestones/M1-final.md) |
| **M2 — Interstellar state and navigation (closed)** | Deterministic global system population, selectable interstellar representations, and owner-accepted system navigation and transitions. | Closed; see the [M2 final brief](../milestones/M2-final.md), which consolidates the delivered M2.1–M2.5 scope. |
| **I1 — Beta UI and naming prototype (interlude)** | Mock up the global HUD, body information pop-up, system/body name indicators, generated names, and session-only renaming | Demonstrate the UI in interstellar and system views; keep supported actions and queries on the shared contract; reproduce generated names and keep object labels readable without overlap; see the [I1 design sketch](../milestones/I1-design.md) |
| **M3 — Barren planetary surface** | Descent onto arbitrary solid-body locations, deterministic multiscale terrain, streaming, stable surface addressing; initial promoted-region editing spike | Surface agrees with orbital geography; leave and revisit without changes; terrain edits persist; bounded memory during traversal |
| **M4 — Atmospheric planets** | Physics-guided atmospheric parameters and convincing orbital rendering | Distinct, plausible atmospheric appearances; no full real-time atmospheric simulation required |
| **M5 — Habitable world generation** | Continental geography, water, climate, winds/biomes and related global generation | Varied, coherent, repeatable habitable worlds; large-scale features remain consistent across representations |
| **M6 — Atmospheric surface transitions** | Extend descent through atmosphere and clouds; vegetation and local environmental/weather effects as needed | Smooth-looking orbit-to-surface transitions on atmospheric and habitable worlds |
| **M7 — City-building foundations** | Spatial model and surface renderer prepared for roads, networks, zoning, objects, terrain adaptation and dense persistent geometry | Placeholder infrastructure and objects can be placed, streamed and recovered; coordinate and edit contracts withstand stress tests |

## Unscheduled nice-to-have proposal

**NICE-TO-HAVE — interstellar and system editor (unscheduled; no milestone or due date).** Provide dedicated interstellar and system views with UI to add, delete and edit supported astronomical objects and their properties in generated gamespace. Permit intentionally unrealistic edits, with an optional validation checker reusing generation's applicable structural, numerical and orbital-stability checks to assess how closely an edited system matches generation-time plausibility criteria.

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

