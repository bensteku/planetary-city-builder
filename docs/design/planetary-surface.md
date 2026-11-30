# Planetary surface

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

