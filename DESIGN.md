# Planetary City-Builder

## Game design vision and document index

- **Original design version:** 0.2 (initial development handoff)
- **Original design date:** 2026-11-24
- **Status:** M1 and M2 are closed. M1 delivered the seeded, editable system sandbox and its system-view foundations. M2 added the deterministic global system catalog, selectable interstellar representations, and owner-accepted transitions between interstellar and system views. See the [M1 final report](docs/milestones/M1-final.md) and [M2 final brief](docs/milestones/M2-final.md). The project is moving on to planetary-surface work; it is not yet a playable economic slice.
- **Audience:** Project owner and Codex (AI-assisted engineering)
- **Working title:** Planetary City-Builder (placeholder, not a branding decision)

This file is the entry point to the project design. The game vision and core experience are summarized here; project-wide design specifications live under `docs/design/`, while the M1 and M2 final reports record the durable state of the completed system and interstellar features. Design documents define what should be preserved as the project evolves, not a complete implementation specification. The project has a polished interstellar-to-system prototype and is moving toward planetary-surface work; it is not yet a playable economic slice.

### Reading conventions

- **DECIDED:** Agreed direction; do not change without discussing it with the project owner.
- **PROVISIONAL:** A recommended engineering choice or illustrative starting point; validate it and revise when evidence warrants.
- **OPEN:** A decision requiring investigation or later game-design discussion.
- **DEFERRED:** Within the possible long-term vision, but not authorized by the current milestone.

Start with the relevant topic documents below and the acceptance criteria for the active milestone. Read additional documents when a task crosses those boundaries; unrelated future gameplay detail is not required context.

---

## 1. Executive summary

**DECIDED.** Build a science-fiction city-builder and logistics game set in a procedurally generated universe of physically plausible star systems and planets. The game combines the economic interdependence and production chains of Anno, the infrastructure-led and largely organic urban development of Cities: Skylines, the statistical simulation philosophy of SimCity 4, and the celestial navigation experience of Mass Effect.

Its defining ambition is the ability to move smoothly between street-level city views, entire planetary surfaces, orbital views, stellar systems and interstellar space, and back again into another settlement. This should feel like navigating one coherent universe, even though the underlying scenes, coordinate systems, geometry, simulation resolutions and rendering pipelines may differ radically.

The game is not a spaceflight simulator, an agent-based city simulator or a factory-machine placement game. Its priority is a compelling city-building and industrial-logistics experience embedded in a visually convincing planetary setting. Physical plausibility matters principally when it improves the experience, creates meaningful constraints or produces a consistent world.

**Engineering direction:** Rust, with Bevy as the modular engine foundation. ECS-first and data-oriented design, a bespoke statistical simulation, specialized planetary terrain and rendering systems as needed, deterministic procedural generation, aggressive spatial/temporal abstraction, and measured performance on ordinary consumer PCs. Preserve Bevy's useful infrastructure; replace or extend subsystems when justified, not as a matter of ideology.

**Current next deliverable:** M2's global interstellar state, generated-system navigation, and smooth system transitions are complete. The next milestone is M3, focused on barren planetary surfaces, deterministic terrain, streaming, and an initial editing spike. No city-building or economic gameplay is implied by that milestone.

## 2. Core game experience

### 2.1 Player fantasy and broad gameplay loop

The player starts with a spacecraft, possibly outfitted according to their choice of corporate or nation-state sponsor (the sponsor system is **OPEN**). They explore generated star systems, survey planets, and select a promising site for a first colony. Planetary resources, fertility, terrain and environmental conditions differ, creating meaningful trade-offs in the choice of settlement location.

The player establishes transport and utility infrastructure, industrial production, public services and development zones. Housing, businesses and other ordinary urban development emerge in response to economic conditions and accessibility rather than requiring individual manual placement.

As the settlement grows, its production chains and population demand commodities that are scarce, expensive or unavailable locally. The player establishes extraction outposts, satellite settlements and eventually further cities, on the same planet or on other worlds. They connect these through infrastructure and interplanetary trade, specialize their settlements, manage industrial throughput, and balance stocks against shipping delays.

Expansion should follow economic necessity and opportunity, not just territorial acquisition. A mining outpost may mature into a substantial city. Mature settlements should be manageable without continuous micromanagement.

### 2.2 Design pillars

| Pillar | Intended experience |
|---|---|
| Planetary exploration | Discover varied, physically plausible worlds; choose where to settle rather than select a prefabricated map. |
| Organic urban development | Build roads, utilities and zones; watch believable, irregular cities emerge around them. |
| Industrial construction | Design and expand functional industrial complexes, with convenient presets for common configurations. |
| Logistics and interdependence | Build an economic network of cities and planets, with meaningful capacity, lead times and resource scarcity. |
| Seamless-looking scale transitions | Experience the immense difference in scale between an inhabited street and the system that contains it. |
| Performance through abstraction | Simulate meaningful outcomes, not every physical process or every inhabitant. |

### 2.3 The money shot (long-term technical demo)

1. Begin at street level in a functioning-looking science-fiction city, with buildings, traffic and industrial activity.
2. Pull back to reveal the city, surrounding landscape and clouds; ascend into orbit.
3. See the whole planet, consistent with the landscape just left behind.
4. Zoom out into the stellar system, where other bodies and their orbital relationships are visible.
5. Move into an interstellar view, select another system, and smoothly transition into it.
6. Approach another planet, descend through its atmosphere, and arrive at another settlement.

This must be visually convincing and responsive. It need not be a physically continuous camera flight, nor does all content need to coexist at full detail. Use context-aware navigation, staged scene changes, camera animations, fades, atmospheric occlusion and cached representations as appropriate. Interstellar travel by the camera is distinct from the later gameplay cost of moving a spacecraft.

The money shot is a technical demonstration, not a complete gameplay vertical slice. A playable economic vertical slice will be a subsequent milestone.

### 2.4 Inspirations and boundaries

- **Mass Effect:** The galaxy/system/planet navigation and close-up presentation. Use it as the primary visual interaction reference for the first two milestones, not as an exact UI or asset specification.
- **Cities: Skylines:** Freeform infrastructure, zoning, organic growth, terrain tools and city-scale visual detail. Do not inherit its need to maintain a large population of authoritative simulated agents.
- **Anno:** Resource scarcity, production chains, interdependent settlements and trade. Do not assume that every local delivery must have an individual vehicle or cargo object.
- **SimCity 4:** Aggregate economic and traffic simulation, terrain editing, and distant city representations. The desired principle is statistical outcomes driving visuals, not a literal reproduction of any proprietary algorithm.

Use original assets, code and visual designs. References describe desired qualities, not a license to copy protected content.

## Design and implementation documents

`DESIGN.md` is the project-wide vision and navigation index. The linked topic documents contain detailed specifications and implementation references for their subjects. The `DECIDED`, `PROVISIONAL`, `OPEN` and `DEFERRED` conventions above apply throughout them.

| Topic | Document |
|---|---|
| City-building, industry and logistics | [City-building and logistics](docs/design/city-building-and-logistics.md) |
| Universe, procedural generation and physical plausibility | [World generation](docs/design/world-generation.md) |
| Editable name lists and CEL conditions | [Name-list files and conditions](docs/design/name-list-format.md) |
| Stellar appearance and presentation | [Stellar appearance](docs/design/stellar-appearance.md) |
| Planetary terrain, editing and streaming | [Planetary surface](docs/design/planetary-surface.md) |
| Rendering, navigation and spatial precision | [Rendering and navigation](docs/design/rendering-and-navigation.md) |
| Technical architecture, performance and verification | [Technical architecture](docs/design/technical-architecture.md) |
| Milestone roadmap and open decisions | [Roadmap and open decisions](docs/design/roadmap-and-open-decisions.md) |
| Closed M1 deliverable and source map | [M1 final report](docs/milestones/M1-final.md) |
| Closed M2 interstellar state and navigation | [M2 final brief](docs/milestones/M2-final.md) |
| Global universe and interstellar implementation notes | [Starfield and interstellar space](docs/implementation/starfield.md) |

For an implementation task, read this overview, the topic pages governing the code or behavior being changed, and the current roadmap. Read multiple topic pages when the change crosses subsystem boundaries. The roadmap describes future intent; it does not authorize work beyond the active, owner-approved scope.

---
