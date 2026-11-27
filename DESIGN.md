# Planetary City-Builder

## Game design, technical architecture and exploratory development roadmap

**Version:** 0.2 — initial development handoff  
**Date:** 2026-11-24  
**Status:** Pre-production; implementation may begin with the approved exploratory scope  
**Audience:** Project owner and Codex (AI-assisted engineering)  
**Working title:** Planetary City-Builder (placeholder, not a branding decision)

This document consolidates the design discussion into a durable source of project context. It is intentionally both a game design document and a preliminary technical design. It defines what must be preserved as the project evolves, not a complete implementation specification. The initial work is a visual and technical prototype, not an attempt to build the entire game.

### Reading conventions

- **DECIDED:** Agreed direction; do not change without discussing it with the project owner.
- **PROVISIONAL:** A recommended engineering choice or illustrative starting point; validate it and revise when evidence warrants.
- **OPEN:** A decision requiring investigation or later game-design discussion.
- **DEFERRED:** Within the possible long-term vision, but not authorized by the current milestone.

For immediate implementation, read sections 1–3, 8–12 and 14. The remaining sections supply architectural context and prevent early decisions from foreclosing future gameplay.

---

## 1. Executive summary

**DECIDED.** Build a science-fiction city-builder and logistics game set in a procedurally generated universe of physically plausible star systems and planets. The game combines the economic interdependence and production chains of Anno, the infrastructure-led and largely organic urban development of Cities: Skylines, the statistical simulation philosophy of SimCity 4, and the celestial navigation experience of Mass Effect.

Its defining ambition is the ability to move smoothly between street-level city views, entire planetary surfaces, orbital views, stellar systems and interstellar space, and back again into another settlement. This should feel like navigating one coherent universe, even though the underlying scenes, coordinate systems, geometry, simulation resolutions and rendering pipelines may differ radically.

The game is not a spaceflight simulator, an agent-based city simulator or a factory-machine placement game. Its priority is a compelling city-building and industrial-logistics experience embedded in a visually convincing planetary setting. Physical plausibility matters principally when it improves the experience, creates meaningful constraints or produces a consistent world.

**Engineering direction:** Rust, with Bevy as the modular engine foundation. ECS-first and data-oriented design, a bespoke statistical simulation, specialized planetary terrain and rendering systems as needed, deterministic procedural generation, aggressive spatial/temporal abstraction, and measured performance on ordinary consumer PCs. Preserve Bevy's useful infrastructure; replace or extend subsystems when justified, not as a matter of ideology.

**Immediate deliverable:** A configurable seeded stellar-system sandbox, with visually credible rocky bodies and gas giants, analytical orbits, and Mass Effect-inspired system navigation and planet close-ups. No city building, surface landing, atmospheric simulation or economic gameplay is needed for this first milestone.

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

## 3. City-building and industrial design

### 3.1 Player-directed versus organic development

**DECIDED.** The city-building experience is primarily Cities: Skylines-like, with more direct control over industrial complexes.

The player explicitly lays out roads, pedestrian routes, public transit, highways, railways, power lines, pipes and other infrastructure. Major facilities such as spaceports, airports, harbors, mines, power plants and public services are intentionally placed or designed by the player.

Along accessible pathways, the player designates residential, commercial and other development zones. Development occurs autonomously according to demand, attractiveness, taxes, available resources, infrastructure, land suitability and related aggregate factors. Exact demand and growth rules are **OPEN**.

Construction and zoning should not be constrained to a rigid visible orthogonal grid. Internal raster or grid structures are entirely acceptable for algorithms and storage.

### 3.2 Procedural organic cities

The desired visual result is a varied, organic-looking science-fiction city. Building footprints and forms should follow roads, irregular parcels and terrain where reasonable.

**PROVISIONAL** development pipeline: infrastructure curves and networks → accessible land and frontage → parcel subdivision → zoning and development decisions → deterministic building configurations → visual assembly.

Prefer reusable architectural modules and shared materials over indiscriminately generating unique meshes. Procedural placement, footprint generation, geometry assembly and facade variation are separate problems. Science-fiction architecture can use elevated platforms, modular structures and other forms that accommodate awkward terrain, but unsuitable parcels must still be allowed to remain undeveloped.

A developed building should have persistent identity, location, footprint, function and enough configuration data to reproduce its appearance. Do not regenerate its identity or layout merely because it is streamed back into view.

### 3.3 Industrial complexes

**DECIDED.** Industry uses modular complexes, with optional convenience shortcuts rather than machine-by-machine factory simulation.

A steelworks, for example, may contain processing modules, storage, utility connections, freight terminals and auxiliary systems. The player can place a predefined small, medium or large steelworks, customize it, or assemble a bespoke complex. Presets must use the same underlying module and production rules as custom complexes. Reusable player blueprints are a promising future extension.

Production depends on installed modules, recipes, available inputs, workforce, utilities, capacity and other modeled constraints. Internal conveyors and individual item movement are not a core requirement. Physical layout may matter through understandable connection, adjacency or space constraints, but these rules remain **OPEN**.

## 4. Statistical simulation and selective logistics

### 4.1 Simulation philosophy

**DECIDED.** The economy is statistical and aggregate by default. Population counts, demographics, employment, inventories, production, consumption, transportation demand, network utilization and related variables are numerical state. Do not model a persistent autonomous citizen, car, packet of goods or passenger for every person, trip or unit of material.

Visual people, local cars and delivery vehicles are sampled or spawned to represent the activity calculated by the authoritative simulation. Their decorative behavior must not determine production, demand, congestion or economic success.

The cost of the simulation should scale predominantly with the number of meaningful economic entities, geographic regions, commodities, network edges and tracked services, not directly with the population or number of visible agents. Off-screen cities continue to operate; they may use reduced update frequency and aggregated batches, but camera visibility must not change economic rules. If a lower-frequency approximation is introduced, test its error and preserve consistency when returning to normal detail.

Notwithstanding the above, it may be introduced as a feature that the player can select any single visual representation of the statistical processes, e.g. a car, which will in that instant be turned into an agent with a plausible agenda, such that the player can follow around selected pedestrians, cars, planes, rockets etc.

### 4.2 Temporal resolution and transport boundaries

| Scope | Authoritative model | Presentation |
|---|---|---|
| Inside an industrial complex | Aggregate inputs, outputs, buffers and capacity | Decorative machinery and internal traffic |
| Within a city / contiguous developed area | Aggregate material transfers with elapsed delivery time and, ultimately, network constraints | Representative local vehicles; not authoritative shipments |
| Between settlements on the same planet | Individually tracked long-distance freight services or vehicles where their identity matters | Actual trains, ships, aircraft or other freight vehicles associated with the service |
| Between planets | Individually tracked spacecraft, timed journeys and cargo manifests | Actual identifiable cargo spacecraft and journeys |
| Between star systems | Individually tracked voyages with abstracted movement between systems | Strategic routes and vessel identity; exact transit presentation is open |

**DECIDED.** Local material transfer is statistical, but not instantaneous. As an initial approximation, a transfer from foundry A to factory B may arrive after a delay based on their distance. Straight-line distance is acceptable as a temporary baseline, not the desired final transport model. Ultimately, connectivity, network travel costs, capacity and potentially congestion should matter so that infrastructure design is rewarded. Avoid all-pairs route computation or per-unit pathfinding; compute and cache aggregate costs at an appropriate resolution.

Goods in transit must remain accounted for. A quantity is deducted from the sender or reserved under a defined accounting rule, exists in transit, and becomes available to the receiver at arrival. Do not create or count it twice. Batch arrivals into time buckets or equivalent compact structures when suitable.

**DECIDED.** Long-distance transport deserves individual identity and timing. A train or rocket bringing in a critical shipment should be trackable, even if ordinary local delivery trucks are decorative. A tracked transport has a stable identity, cargo, route, departure/arrival times and relevant operational state. Its position may be evaluated analytically on demand, using a route spline, orbital approximation or other inexpensive function rather than continuous physics integration. The existence and cargo of the transport are authoritative; its rendered representation is not.

The above does not preclude that even on long-distance connections statistically generated visual feedback is also used (i.e. persistent interplanetary traffic, commuters using a planetary rail- or airline etc.) where appropriate.

### 4.3 Logistics hubs and strategic depth

Freight stations, harbors, spaceports and other terminals are natural interfaces between aggregate local economies and individually tracked long-distance services. They may have storage, handling throughput, loading/unloading durations, operating costs and capacity limits.

Local logistics emphasize throughput; long-distance logistics additionally emphasize lead time, reliability, stockpiles and scheduling. A city can run out of an imported resource between deliveries even when its average supply is sufficient. Fleet size, cargo capacity and reserve inventory therefore matter.

Realistically expensive interplanetary transport is an option, not yet a fixed rule. Gravity, distance, fuel and travel time may influence costs; detailed gravitational-field integration, realistic launch windows, exact delta-v budgeting, FTL lore and player-controlled ship mechanics remain **OPEN**. The system should support simplified Newtonian or analytical approximations rather than require full astrodynamics.

### 4.4 Execution model (future)

**PROVISIONAL.** Use periodic batch updates for aggregate processes and discrete events for significant state transitions (departures, arrivals, construction completion and possibly depletion). Keep simulation time independent of render frame time. Predictable motion can be evaluated analytically. Time acceleration, pauses and long elapsed-time advancement must eventually respect event ordering and inventories. Do not implement the full scheduler during the first visual demo.

## 5. Universe, generation and physical plausibility

### 5.1 Global hierarchy and identity

Conceptual hierarchy: universe → stellar systems → celestial bodies → surface addresses / regions. Settlements and infrastructure are persistent geographic and economic objects, not children whose lifetime depends on the current render scene.

Use stable domain identifiers for systems, planets, moons, chunks, buildings and tracked transports. Runtime ECS entity handles are not durable save-game IDs. Maintain parent relationships for orbital evaluation and geographic anchoring. Different systems need not be loaded at high detail concurrently.

### 5.2 Procedural generation

**DECIDED.** A seed-driven, parameterizable generation sandbox is a first-class development tool, and eventually a foundation of gameplay. Generation and explicit regeneration may use computationally intensive, configurable models; their outputs become stable, versioned world data and parameters that runtime can evaluate cheaply.

**DECIDED — generation/runtime boundary (cross-cutting).** This applies to stellar systems and every planetary layer, including geology, terrain, hydrology, atmospheres, climate, rivers, mountains, cloud cover and weather. Generation may use arbitrarily sophisticated or expensive calculations—including long-running numerical simulations—when they materially improve the generated world's quality, coherence or realism. Examples include N-body calculations to derive a stable analytic orbital model, and erosion, fluid or climate models used to produce global fields and initial environmental state. The fidelity of the generation method does not require the game to repeat that method during play.

Each expensive generation process must reduce its results to deterministic, versioned runtime data: for example, orbital elements, compact physical parameters, regional summaries, sampled or hierarchical fields, deterministic seeds and initial conditions. Runtime behavior should use cheap analytical or statistical evaluation, lookups and bounded local updates over those results. Do not put a global physics, climate, erosion or fluid solve in a frame-time path. Any continuing gameplay process must have an explicit runtime representation and update budget; it need not reproduce the expensive generation process. This permits high-fidelity world creation while keeping simulation, streaming and rendering performant.

Generation still has user-facing latency, memory and reproducibility constraints. Global generation or baking may be expensive, but it must be bounded and cancellable where appropriate. On-demand chunk generation is also allowed when it samples or locally refines the established global results using bounded asynchronous work; it must not silently repeat a planet-wide solve. See section 6.4 for terrain streaming constraints.

Generation pipeline, from coarser to finer:

1. **Astronomy:** stars, celestial composition, masses, radii, orbital elements, rotation, moon systems.
2. **Physical properties:** gravity, atmospheric potential, thermal conditions and broad geological properties.
3. **Global geography:** large-scale elevation, craters, continents, oceans, drainage, climate, biomes, resources and fertility as appropriate to body type.
4. **Local detail:** deterministically sampled elevation and materials, vegetation, rocks and similar features at requested resolutions.
5. **Runtime presentation:** lighting, rotation, orbital phase, clouds, simplified weather, seasons where useful and player modifications.

The first milestone implements only the relevant subset of astronomy and simple visual generation. Subsequent milestones introduce global geographical and environmental models. Not every property needs to be physically simulated; a coherent generated approximation is preferable to an expensive scientific model that does not improve the game.

### 5.3 Orbits and time

Use generation-time established orbits with cheap runtime position evaluation. Runtime orbital motion is a hierarchy of fixed Keplerian ellipses with analytical/semi-analytical phase evaluation; do not integrate gravitational interactions per frame. For generated scenarios, realistic profiles should favor plausible ordering, sizes, periods and non-intersecting orbital envelopes, but these are profile tendencies rather than universal hard limits. Generation may use more involved calculations to derive the runtime parameters.

No runtime N-body integration, continuous gravitational field simulation or general rigid-body physics is required. One-time generation may use more involved orbital fitting or simulation, even N-body methods, when that produces stable parameters that are cheap to evaluate at runtime. Physical radius, mass, gravity and distances should be distinct from exaggerated display scale or camera coordinates. Use an explicit game/sandbox time and configurable presentation time scale, not real wall-clock time as a source of world truth.

The physical model must represent multiple stars and moons, including hierarchical systems such as a close binary with a more distant third star orbiting their shared barycenter. Use explicit orbital-frame/barycenter nodes where needed so analytic orbits compose through the hierarchy; these nodes need not be visible celestial bodies, but their mass and coordinate semantics must be explicit. The model is not a runtime N-body simulation and does not claim long-term stability. Every celestial body also has a spin pole, signed angular speed and phase at the simulation epoch. Define the pole in the system reference frame, phase about the body's local spin axis in radians at the declared epoch, and signed angular speed in radians per second. Evaluate orientation analytically from those values and sandbox time, including tilted and retrograde rotation.

Keep physical values separate from profile preferences and display transforms. Realistic generation profiles should draw correlated stellar and orbital parameters from reference distributions (for example, stellar sequences and Solar-System-informed orbital ranges). A profile is a prior, not a locked system class: profiles may be blended, and explicit settings or ordinary random variation may yield unusual or unrealistic but representable systems. Structural validity and numerical safety are hard requirements; astrophysical plausibility is not. Generation may perform expensive calculations once to produce simple runtime parameters.

### 5.4 Determinism and evolution

The same seed, normalized settings and generation version must reproduce the same base world in the defined supported environment. Derive per-system, per-body and per-stage random streams from stable IDs and domain tags so unrelated generation order or parallel scheduling does not perturb existing objects. Use an explicitly chosen reproducible PRNG and stable seed derivation, not a process-randomized hash or an unspecified default RNG.

Record generator versions and parameters. Start with repeatability in a pinned build and platform; promise exact cross-platform floating-point or GPU output only if explicitly tested. CPU authoritative geography must not depend on nondeterministic GPU rendering. Maintain regression fixtures for representative seeds.

A seed is not a save format by itself. Future saves must preserve player modifications and any generated baseline data that cannot safely be reconstructed after generator changes. Versioned algorithms, baseline snapshots or migration policies are future choices; do not silently regenerate established worlds with incompatible rules.

## 6. Planetary surface and persistent terrain

### 6.1 Virgin and promoted chunks

**DECIDED.** Every planet should have an arbitrarily explorable surface (where meaningful for that body type). The long-term target is unrestricted zoom and pan over solid terrain, not a fixed list of predetermined landing maps. If smooth travel proves technically infeasible, constrained local scenes or loading transitions remain an acceptable fallback, while preserving geographical consistency.

Conceptually, the planetary surface consists of square-like chunks. Virgin chunks are read-only geographical terrain generated on demand, with minimal persistent storage and bounded generation and RAM costs. A selected settlement location promotes an initial chunk or region to persistent, editable terrain. Adjacent chunks can eventually be promoted, up to a gameplay-controlled regional limit (e.g. permits). Promotion must not require reallocating an entire growing settlement-sized heightmap.

A cube-sphere with hierarchical quadtree rendering tiles is a **PROVISIONAL** candidate; a sphere cannot be tiled by equally sized, perfectly square flat patches without distortion. Evaluate face boundaries, sampling continuity and local metric distortion before choosing. Distinguish stable persistence chunks from transient rendering tiles and LODs: they need not have the same dimensions or topology at every scale.

### 6.2 Terrain editing

**DECIDED.** Within promoted areas, support city-scale terrain utility edits (grading, filling depressions, canals) and broad map-editor-style landscape shaping (mountains, valleys, river courses). Planet-wide terraforming is explicitly not required. The player should survey generated terrain to find favorable large-scale geography.

A grace boundary at the perimeter of the combined editable area blends modifications back toward the unmodified surrounding landscape. Internal boundaries between adjacent promoted chunks should not impose smoothing. Keep authored edits separable from the effective blended terrain so expansion does not permanently erase prior edits. Define how the smoothing recalculation affects existing structures before implementing expansion.

Persist modifications independently of render meshes. The orbital view must eventually reflect major landscape changes through derived, invalidatable coarse representations. Heightfield-based terrain is a plausible baseline, not a commitment to arbitrary caves, overhangs or volumetric editing; tunnels may be implemented separately. Water and hydrology need explicit boundary conditions and are deferred beyond the first elevation-editing prototype.

A later guided regeneration of undeveloped geography (e.g. requesting a river near a colony) is an optional stretch feature. It would have to preserve existing settlements, terrain anchors and infrastructure. Do not implement or promise this in early milestones.

### 6.3 Long-distance planetary infrastructure

**DECIDED.** The player should eventually be able to manually route and commission planetary-scale infrastructure such as highways, railways and power lines across virgin terrain without promoting every traversed chunk. Virgin terrain is therefore not synonymous with absence of persistent state.

Use persistent geographically anchored network records independent of the chunk's edit status. Generate visible geometry as regions stream in. How to handle grading, cuts, tunnels, bridges, utility easements and controlled local terrain modifications on unpromoted terrain is **OPEN**. Reserve the conceptual distinction now; implement none of this in M1.

### 6.4 Surface streaming and terrain consistency

A local terrain tile must agree with its planet's global geographical representation. Independently generating unrelated noise fields at each scale is not sufficient. Global low-frequency features must remain stable as detail increases; add high-frequency detail hierarchically. Seam rules must cover tile edges, cube-face edges and LOD transitions.

Use bounded asynchronous work queues, prioritized requests, cancellation or stale-result rejection, cache eviction and coarse fallback geometry. Keep generation, CPU mesh preparation and GPU upload separately budgeted when practical. Expensive global geology, drainage or climate calculations should feed stable planet-wide fields; on-demand tiles sample those fields and add only bounded local detail. Do not block a frame waiting for an optional high-detail asset. A rapid pan or descent may briefly reveal coarser detail, but should not cause sustained freezes or unbounded memory growth.

## 7. Rendering, navigation and spatial precision

### 7.1 Separate domains, coherent world

| Domain | Presentation |
|---|---|
| Interstellar | Star registry, spatial map, selection and transition targets |
| Stellar system | Stars, orbits, bodies, later spacecraft and trade overlays |
| Planetary/orbital | Body close-up, surface appearance, later atmosphere, clouds, geography and city overlays |
| Local surface | Detailed terrain, buildings, infrastructure, vegetation and activity |

These are presentation domains, not separate incompatible worlds. Store persistent world truth independently; extract or derive the renderable data each domain needs. No obligation to keep all scenes resident or use one universal transform hierarchy.

Camera behavior may change with context (system navigation, orbiting a selected body, local terrain navigation). Smoothness can be achieved with scripted blends, target-relative transforms, deliberate camera motion and atmospheric masking rather than geometric continuity. Loading and streaming need fallback representations.

### 7.2 Coordinates

Do not attempt to represent light-years, planetary radii and street-level geometry in a single ordinary f32 world space. Keep physical and geographic coordinates in suitable high-precision or hierarchical representations. Render using camera-relative, body-relative or local-origin f32 coordinates where appropriate. Subtract high-precision positions before narrowing to f32, not afterward.

By M3, define a stable mapping from a planet-relative surface address to its local construction/render coordinates. Addressing must not change when the camera origin moves, a tile's LOD changes or a chunk is promoted. Local Cartesian frames are useful for construction; account for curvature and projection distortion when regions grow or connect. Exact coordinate types, ellipsoid/sphere assumptions and rebase policy are **OPEN**.

### 7.3 Visual LOD and cached cities

Use whatever visual shortcuts sell the intended experience within budget: texture-based spheres, normal maps, hierarchical terrain, instanced vegetation, simplified buildings, impostors, cached images, city surface overlays and illumination. A distant city can be represented by baked views or derived surface imagery and later replaced by streamed geometry. Consider lighting changes, viewing angle, terrain relief and invalidation on construction or demolition; a single screenshot is not a general-purpose intermediate-distance solution.

Logical buildings and active rendered entities must scale independently. Hundreds of thousands of persistent buildings must not imply hundreds of thousands of active detailed meshes or per-frame CPU updates. Persistent GPU-resident instance buffers, changed-record uploads, spatial culling and indirect drawing are long-term candidates; validate support and benefit on target hardware. Do not implement a bespoke urban renderer during M1.

### 7.4 Atmosphere and weather

Atmospheric planets, climate-guided biome distribution, oceans, clouds, winds and weather should look convincing. Expensive climate/geography calculations can run at generation time and feed cheap runtime presentation (e.g. regional weather probabilities and seasonal temperature estimates). Full fluid dynamics is not a goal. Gas giants in M1 can be textured/shaded spheres with procedural band patterns; this is a visual approximation of an atmosphere, not a claim that gas giants lack one.

## 8. Technical architecture

### 8.1 Engine and language (DECIDED)

- Rust, with Bevy as the starting engine and `bevy_ecs` as the initial ECS foundation.
- Prefer stable Rust and a pinned, compatible Bevy release, with committed `Cargo.lock` for the application. Confirm version-specific APIs against the installed dependency's documentation before writing code. As of this document, Bevy 0.20 is the current release series announced by the project; verify the actual patch release at setup and record the choice. Do not assume the unversioned quick-start snippets match that release.
- Start using Bevy's standard rendering, window/input, assets, scheduling and other suitable subsystems. Its modularity lets us introduce specialized pipelines or use its underlying wgpu facilities when necessary.
- Do not write our own general-purpose ECS, graphics abstraction, asset pipeline or engine fork initially. We own the domain model, generation, statistical simulation and specialized rendering/streaming behavior. Replace generic infrastructure only when a concrete requirement or measured bottleneck warrants it.
- Desktop PC is the intended platform. Exact initial OS, graphics backend and reference hardware are to be established with the project owner.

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

Authoritative model and generation → derived spatial/economic views → presentation extraction → engine renderer. User input submits commands that change model state; the renderer does not become an alternative source of truth. Keep versioned definitions separate from transient runtime caches and scene entities. Each subsystem should declare what data it owns, reads and writes.

Different work runs at different frequencies: camera and visual presentation per frame; orbital position evaluation as needed; streaming decisions at an appropriate cadence; economic and urban growth later on their own simulation schedules. Parallelize independent numerical kernels and generation work when justified. Avoid holding world/resource locks across expensive work or doing per-frame full-world scans when work can be limited to changed or relevant state.

### 8.4 Shared action and scripting interface (DECIDED)

Every important player-level action must be available through ordinary in-game controls, offline scripts/scenarios, and a live development command interface. These are different input channels for the same typed actions: they must enter the same validation, state-transition and command-application implementation. A script-only shortcut that directly mutates ECS state does not verify the real player action and is not an acceptable substitute.

The shared interface represents meaningful game actions, not every internal Bevy operation or implementation detail. Initial camera actions include pan, orbit, zoom, focus/select, return to overview and scale-mode changes. As the game grows, extend the same contract to generation settings and regeneration, system/body navigation, terrain edits, road and utility placement, construction, simulation controls, and other important player actions. Provide corresponding read-only state queries so a scenario can inspect results, including camera state, selected stable IDs and relevant world state.

Commands should target stable domain identifiers rather than persistent ECS entity handles. Validate arguments and preconditions at the command boundary, return structured success/error results, and apply state changes at an explicit update or simulation boundary. The offline runner, live development interface and normal controls must preserve command ordering and call the same implementation. Simulation effects use explicit game time; rendering and camera scenarios record the frame/time inputs needed to reproduce their result.

Offline scenarios should run without a graphics device when they exercise only generation or authoritative world logic. Visual scenarios use the normal renderer with controlled seed, settings, viewport and command sequence, then capture images alongside enough run metadata to reproduce them. The live control channel sends commands into the running application; it must not mutate the Bevy world from an I/O thread or expose arbitrary code execution. Keep that channel local and development-only unless a later product requirement justifies otherwise.

Begin with serializable typed commands and a small versioned scenario format. Do not build a custom scripting language until concrete scenario needs exceed what data-driven command sequences can express.

**M1 transport decision:** use Bevy Remote Protocol's JSON-RPC HTTP transport for development control, behind the opt-in `dev-control` Cargo feature and `--control-http` run argument. Bind to loopback. Replace Bevy's generic ECS methods on both main and render worlds with a small `game.*` allowlist; never expose arbitrary component/resource mutation through the game control surface. Version the game payload independently of BRP. Normal controls, single live commands and scenario steps enter the same bounded main-world action queue and executor. Scenarios are ordered JSON action lists with optional frame waits; explicit sandbox-time setting and pause/resume actions plus read-only inspection support repeatable visual captures. The first scenario runner is rendered and window-backed; a headless scenario runner remains a separate future capability for commands that do not require presentation.

### 8.5 Initial code organization (PROVISIONAL)

Favor a small project, with modules rather than speculative micro-crates. Separate headless logic from rendering and UI in dependency direction. The following is a conceptual starting point, not a mandatory scaffolding checklist:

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

## 10. Milestone roadmap

The following ordering is agreed. These are visible capability gates, not time estimates. Each milestone should leave a working demonstrable build; update this document when an approved architectural decision changes the roadmap.

| Milestone | Deliverable | Completion gate |
|---|---|---|
| **M1 — Stellar system sandbox** | Seeded, configurable single- and multi-star systems; editable physical/orbital properties and spin; simple rocky bodies and gas giants, moons, convincing orbits and planet close-ups | User can regenerate, inspect, edit and navigate a visually credible system; same seed/settings reproduce the same model |
| **M2 — Interstellar navigation** | Multiple seeded systems, galaxy/interstellar view and smooth system transitions | Select systems and navigate between them; stable identities and repeatable layouts; no visible dependence on unrelated generation order |
| **M3 — Barren planetary surface** | Descent onto arbitrary solid-body locations, deterministic multiscale terrain, streaming, stable surface addressing; initial promoted-region editing spike | Surface agrees with orbital geography; leave and revisit without changes; terrain edits persist; bounded memory during traversal |
| **M4 — Atmospheric planets** | Physics-guided atmospheric parameters and convincing orbital rendering | Distinct, plausible atmospheric appearances; no full real-time atmospheric simulation required |
| **M5 — Habitable world generation** | Continental geography, water, climate, winds/biomes and related global generation | Varied, coherent, repeatable habitable worlds; large-scale features remain consistent across representations |
| **M6 — Atmospheric surface transitions** | Extend descent through atmosphere and clouds; vegetation and local environmental/weather effects as needed | Smooth-looking orbit-to-surface transitions on atmospheric and habitable worlds |
| **M7 — City-building foundations** | Spatial model and surface renderer prepared for roads, networks, zoning, objects, terrain adaptation and dense persistent geometry | Placeholder infrastructure and objects can be placed, streamed and recovered; coordinate and edit contracts withstand stress tests |

Scriptability is cross-cutting, not a separate gameplay milestone. Introduce it with M1 navigation actions and scenarios, then extend the same action contract as generation, editing, construction, simulation and travel features are implemented. Every important player-level action must be available through the game UI, offline scenarios and the live development channel.

M3 may be split into smaller landing, streaming and persistence experiments. M7 is groundwork, not full Cities: Skylines-style gameplay. After these, define a separate playable colony slice with a small resource chain, zoning and infrastructure, then test a second settlement and timed trade. No commitment to a particular later milestone order yet.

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
- Measure shader and overall release-mode CPU/GPU frame time where available; record hardware, graphics settings, seeds and scenarios. Start shader-first, and consider baking only if visual results or measured cost justify it. Check regeneration/resource behavior with appearance parameters present. Do not claim graphical performance from headless checks.

**Acceptance:** Several deliberately chosen reference seeds show visibly distinct rocky and gas-giant bodies, with consistent reappearance on selection/regeneration. Chosen scenarios show body-local appearance aligned to different spin poles and visible rotation consistent with simulation time. The owner reviews screenshots or a local run for visual quality. Record shader, texture and frame costs, shortcomings and promising alternatives. The M1 demo is documented and reproducible; automated correctness checks pass, and any frame-time spikes or resource growth have reproduction steps. Provide a concise backlog and recommendation for M2, not M2 implementation.

### Suggested first session

The initial Codex task should be M1.0 only. After confirming the engine/toolchain and running the smoke test, review the result together. If the repository already contains a suitable baseline, propose a read-only review followed by M1.1 instead. Do not start terrain, climate, cities or a custom renderer during this first session.

## 13. Principal risks and open decisions

| Risk / decision | Why it matters | When to address |
|---|---|---|
| Bevy API churn and ecosystem maturity | Version mismatches and upgrades can derail AI-generated code; some advanced rendering functionality may require custom work | Pin at M1.0; evaluate upgrades separately |
| Display versus physical scale | Usable system views cannot blindly use real sizes and orbital distances | M1.2–M1.3 |
| Hierarchical orbit and edit semantics | Barycenter frames, dependent stars and authored versus mass-derived periods must compose predictably when parameters change | M1.4 |
| Spin coordinate conventions | Pole, phase, signed rate and body-local appearance must agree across simulation and rendering | M1.4 before M1.5 appearance |
| Cross-scale numerical precision | Jitter, depth artifacts and incompatible locations | M1 camera spike; stable geographic contract M3 |
| Deterministic global/local terrain | Visual continuity, reproducibility, saves and edit compatibility | M3, before constructing cities |
| Promotion and boundary smoothing | Edge discontinuities, expansion and deformation under existing buildings | M3 prototype; before M7 construction |
| Planetary-scale geometry and streaming | Generation/upload latency and memory pressure | M3; repeat at M6/M7 |
| Habitable geography and hydrology | Complex global dependencies, risk of indefinite realism work | M5; prioritize coherent visible outcomes |
| Procedural parcels and freeform roads | Irregular lots, topology, slopes and large network costs | M7 onward |
| Aggregate network assignment and temporal logistics | Can be expensive even without individual agents; conservation and scheduling correctness | Future economic vertical slice |
| GPU cost of visually unique cities | Procedural meshes/materials, shadows, visibility and uploads | M7 synthetic benchmark; specialize as needed |
| Hardware targets, world scale, editable chunk size/resolution | Establish realistic budgets; do not hardcode guesses | Hardware baseline M1; terrain budget M3 |
| Game time, orbital transport realism, sponsor system, economy and progression | Important gameplay design but not needed for the first visual prototype | Later design work |

If a requirement turns out to be impractical, discuss the trade-off with the owner. Preserve the experience rather than a particular implementation. For example, if true seamless planetary panning fails, restrict travel or mask transitions before abandoning the ability to explore and settle varied locations.

## 14. AI-assisted development and review protocol

The project owner directs game design and architectural choices and reviews exploratory outcomes. Codex acts as an engineering collaborator, not an autonomous product designer. It should be critical of assumptions, identify algorithmic and performance weaknesses, and propose alternatives with trade-offs. Its output must be reviewable by a software professional.

For each task:

1. Read `AGENTS.md`, this design document, existing code, relevant decisions and the current task scope. Inspect before assuming the project structure or dependencies.
2. Propose a brief plan for nontrivial changes. Identify significant unknowns, architecture choices, likely bottlenecks, acceptance criteria and expected files. Seek approval for material departures, new dependencies, unsafe code, engine forks, durable formats or cross-milestone work; do not request approval for routine local implementation details within agreed scope.
3. Implement a small, coherent change using version-appropriate APIs. Prefer simple, correct, measurable algorithms; data-oriented code where relevant. Avoid speculative abstraction and broad refactors. Leave future work unimplemented rather than add empty systems or misleading stubs.
4. Run relevant formatting, compilation, tests and diagnostics. Add meaningful tests for deterministic kernels, numerical invariants, invalid inputs and persistence when relevant. Profile performance-sensitive work in release mode and report the actual workload.
5. Summarize what changed, commands and results, evidence (screenshots or steps to verify visuals), known limitations, unresolved design questions and proposed next step. Clearly distinguish verified behavior from estimates and untested GPU/visual behavior. Stop at the agreed review gate.

Keep a lightweight record of material design decisions: context, alternatives, decision, rationale, consequences, validation evidence and status. Use an ADR file only when appropriate, or a short decision entry in milestone notes. Do not silently rewrite the project's intent or treat a prototype's accidental behavior as a permanent contract. The design document should evolve by explicit review, not unilateral changes.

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

**Immediate next decision:** Verify the local environment, agree on the M1.0 smoke-test scope and pin Bevy/Rust. Then build the minimal runnable stellar-system prototype in successive reviewed steps. Keep the long-term city-builder vision in mind, but let the first visible result be small, excellent and measurable.
