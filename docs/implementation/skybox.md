# Interstellar skybox and galaxy view

**Status:** Planned feature guide. The bounded interstellar play area is the agreed initial direction; its extent and the sky-population distance settings remain open. Multi-system navigation and the galaxy view are deferred features. This guide records design intent and a staged implementation path; it does not authorize work beyond the owner's active task.

## 1. Feature discussion

### Purpose and expected result

The current system view presents empty black space outside of generated game objects. A distant sky population should give the view depth, color and a sense of a larger inhabited galaxy. The player will see a seeded, observation-informed population of unsimulated point sources across the full visual sphere around the playable interstellar region, plus selected larger astronomical features. From different generated systems, the fixed population should appear to shift subtly with viewpoint.

“Skybox” is a convenient feature name, but the stellar field cannot be only an infinitely distant cubemap. Quasi-stars need positions and distances in a shared interstellar or galactic coordinate frame so that camera movement can produce parallax. Their positions remain fixed; they have no proper motion or simulation of their own.

### Two sources, one point visual

All systems other than the active one will be represented as points when viewed from within a system. Quasi-stars and actual systems use the same point-visual path. Their input data differ:

- **Quasi-stars** are generated global runtime data. Their positions and visual source properties are sampled from a configurable, versioned population model. They are never simulated systems and cannot be selected for travel.
- **Actual systems** provide a compound visual-emittance input derived from their real generated emission sources. Their bodies and internal structure are not individually rendered from another system.

Keep the source types and stable identities distinct in code. The shared visual path should receive the needed point position, apparent intensity and color from a source adapter. Future system marking, inspection and selection can then attach to actual-system identity without duplicating or changing the point renderer. Selection, hover feedback, labels and travel targets are interaction layers over the shared visual cue.

### Global generation and coordinate frame

The quasi-star population is generated once for a save/universe, separately from system-specific generation. Later generation of an additional system must not reshuffle the global sky. Generation should use a global seed, stable generator version and explicit settings, with stable IDs and independently derived random streams. Save behavior must preserve the realized sky or enough versioned provenance to reproduce it reliably after generator changes.

The game world is set in the Milky Way, in a region adjacent to the space around Earth. The exact region placement and allowed randomization remain to be defined. A stable transform should place the interstellar play area in a galactic frame, and the same frame should anchor quasi-stars and known astronomical fixtures. During current single-system development, place the system at the origin of the future interstellar frame through an explicit temporary mapping. Keep this interstellar frame separate from system-barycentre coordinates and their system-local render frame.

At runtime, calculate each quasi-star's view-relative direction and distance from the active system's interstellar position and its fixed galactic position. This supplies viewpoint parallax while the star itself remains unmoving. Do not narrow large absolute coordinates to `f32` before subtracting the view origin; follow the coordinate-domain and unit discipline in [rendering and navigation](../design/rendering-and-navigation.md) and [scale-robust rendering](scale-robust-rendering-and-distant-object-presentation.md).

### Bounded play area and population distances

The initially playable interstellar region has a hard finite bound. Quasi-stars are placed outside the complete reachable volume, with a separation margin, and remain background sources for the life of the save. Approaching one never promotes it into a generated system. This keeps global sky generation independent from system generation and avoids the need to create systems that match an already-visible point's appearance.

The play-area extent is intentionally undecided. Quasi-star distance and distribution must be generation inputs rather than constants tied to one assumed extent. Their semantics need to state how the generated population stays beyond the actual reachable volume (for example, through a minimum gap from that volume plus a configured distance distribution). Validate settings and generated positions against the bounded region. Changing the region or relevant population settings may require regenerating the sky as part of global generation.

### Observation-informed population and fixed features

The synthetic sky should draw from a reasonable distribution based on real observations from Earth. It should produce varied apparent brightnesses, colors, distances and directions, including large-scale directional structure. The model's goal is a convincing, reproducible background; it does not claim that quasi-stars are a complete or scientifically exact stellar census. Any observation-derived tuning should define its photometric band and account for the fact that observed samples have selection and visibility limits. Runtime generation must use local/versioned data or fitted distributions, with no online dependency.

Represent notable fixtures separately from the generic point population and anchor them to the same galactic frame. Planned fixtures include Sol (an otherwise unmarked point with an identity indicator on hover), the Milky Way and its companion galaxies, including Andromeda, plus other selected large night-sky features. Extended galaxies and diffuse features may need extended visual representations instead of point sprites. Reserve fixture identities during quasi-star generation so the population cannot create a duplicate source at the same location.

### Deferred galaxy view

At maximum zoom-out from the future interstellar view, the camera should smoothly transition to a rotatable, draggable Milky Way view. It should show Earth and the coordinate center of the bounded playable region in their correct relative positions, with settled areas, Andromeda and several satellite galaxies also visible. The generated quasi-sky is irrelevant at this scale: it may be omitted and does not need to remain correctly framed. Of the galaxy-view features, only Earth and the playable-region center require an accurate relative placement. Other features can use positions chosen for the galaxy presentation. Zooming inward returns smoothly to the same interstellar region. This is a separate deferred presentation mode, not a requirement for the initial point-field implementation.

Settled areas may also show boundaries or indicators for directions where expansion is blocked. Treat those as strategic map overlays with their own gameplay rules, not as changes to the astronomical background population.

### Constraints

- The background population is static in galactic coordinates. Viewpoint changes create parallax; stellar proper motion is out of scope.
- System-level source motion, source variability and full photometric simulation are out of scope unless later gameplay needs them.
- Quasi-stars are visual background data, not hidden gameplay systems. Only actual systems can be marked, selected or used as travel destinations.
- Population size, distance parameters and view culling must have explicit bounds. Do not infer frame-time or GPU performance from the number of generated entries alone; measure representative release workloads when implementation makes performance claims.
- Shared point rendering does not imply shared identity, data ownership or interaction behavior.

## 2. Implementation step guide

The steps build the distant field first. Actual-system inputs require multi-system data and navigation; the galaxy view follows as a separate deferred mode. Keep each step reviewable, preserve the current M1/M2 boundary, and route supported feature actions and data queries through the shared typed command/query contract described in [technical architecture](../design/technical-architecture.md).

### Step 1 — Define coordinate and bounded-region contracts

1. Define the galactic/interstellar coordinate domain, explicit units and high-precision representation. Define how an active system's barycentre maps into that frame.
2. Represent the bounded playable region as inspectable configuration or generated universe data. Choose its exact shape and extent only when the owner authorizes that decision.
3. Define quasi-star distance settings in relation to that volume, including a safety gap and validated distribution bounds. Keep those inputs independent of the still-open play-area size.
4. For the single-system prototype, map the system barycentre to interstellar origin through a clear adapter. Do not merge system-local and galactic coordinates.

**Acceptance:** Coordinate values and conversions declare units; the active system can be placed in the future frame without changing its system-local state; valid sky settings can keep all generated background sources outside the reachable region.

### Step 2 — Add deterministic global sky data and settings

1. Define stable IDs and typed records for quasi-stars, known fixtures and point-source inputs. Keep visual source data separate from ECS render entities.
2. Add versioned global settings for population size/density, position and distance distributions, and appearance/source distributions. Keep parameters bounded and inspectable; do not choose permanent defaults before visual review.
3. Generate global sky data once at universe/save creation, using a seed and stage/object-specific random streams independent of system generation. Bound generation work and memory.
4. Record the global seed, generator version and normalized settings in inspection data. Choose a persistence strategy that preserves the realized sky or reproducibly reconstructs it across generator changes.

**Acceptance:** Repeating global generation with the same seed, normalized settings and version produces the same canonical sky records and IDs. Generating systems in a different order does not change those records. Invalid or unbounded population settings are rejected with useful diagnostics.

### Step 3 — Establish population calibration and astronomical fixtures

1. Choose whether the initial population model uses a compact offline observational catalogue, fitted distributions, or a combination. Keep its provenance and version explicit.
2. Fit or configure directional structure, distance, apparent brightness and color distributions. Document their intended observational band and approximation limits. Keep physical source properties and apparent point-cue properties distinguishable where both are stored.
3. Add stable fixture records for Sol, the Milky Way, Andromeda, satellite galaxies and any other agreed large features. Store galactic-frame placement and representation kind; use extended render inputs where a point would be misleading.
4. Check for duplicate fixture/population sources and ensure fixture locations respond consistently to the seeded player-region placement.

**Acceptance:** Seeded examples show directional and brightness/color variety consistent with the chosen observational target. Fixture locations are stable and inspectable, and fixture identities do not collide with quasi-star identities.

### Step 4 — Build the shared point-source visual path

1. Add a typed source adapter that converts quasi-star records into common point-render inputs. Define the same input contract for a future actual-system emittance adapter.
2. Reuse the existing unresolved stellar-point presentation where its color, blending, depth and exposure behavior fit. Keep source-specific calculations outside the shared cue renderer. Use linear-light accumulation and the camera's established exposure/tonemapping path.
3. Render a bounded, culled set of points using shared geometry/buffers or another measured Bevy-supported path. Avoid one heavyweight entity or unique render asset per background point.
4. Define the resolved-object-to-point handoff and offscreen/frustum behavior where applicable. A point should remain stable through zoom and camera transitions without abrupt intensity changes.

**Acceptance:** One quasi-star and overlapping quasi-stars produce stable, finite point cues with expected color/intensity accumulation. The rendering code consumes the shared point input contract and does not depend on quasi-star identity.

### Step 5 — Integrate viewpoint-relative positions and system navigation

1. Project fixed galactic positions relative to the active system through the explicit system-to-galactic transform. Subtract the high-precision view origin before converting to renderer coordinates.
2. Update view-relative directions as the player changes active system or interstellar position. Keep the sky records fixed so only observer position changes.
3. Integrate the distant layer with system camera transitions, visibility, selection rays and existing unresolved-body cues. Keep background objects behind in-system render content and avoid interference with body picking.
4. Use the temporary origin mapping for the single-system development build until the interstellar map exists.

**Acceptance:** Translating the active system within the bounded region changes the apparent sky consistently while leaving sky records and system-local coordinates unchanged. Repeated camera transitions do not introduce sky jumps, coordinate precision artifacts or false body selections.

### Step 6 — Expose supported queries, controls and actual-system inputs

This step depends on multi-system generation and navigation. Add the actual-system emittance adapter to the shared point path using all supported generated emission sources, including stellar and disk emission where present. Convert their aggregate visible contribution into the same point input used by quasi-stars, with a defined color/intensity mapping. Keep the system's stable ID available alongside the visual input.

Expose supported population settings, generation state and inspectable point/source data through the shared typed action/query contract and development HTTP allowlist. Add marking, hover identity, selection and quick-travel actions for actual systems through that same contract. Keep these affordances separate from the shared point rendering code. Document new development shortcuts in the [key-toggle reference](../dev-key-toggles.md) if any are added.

**Acceptance:** A quasi-star and an actual system use the same point rendering path but remain distinguishable in inspection and identity. Actual-system markers, selection and travel target only real systems. Ordinary controls, scenarios and live commands share validation and behavior.

### Step 7 — Add the deferred galaxy-scale view

1. Place Earth and the coordinate center of the bounded playable region using their required relative positions. Place settled areas, galaxy fixtures and any settled-space boundaries or blocked-direction indicators for the galaxy presentation without requiring positional agreement with the quasi-sky.
2. Implement a separate galaxy presentation state with rotate, drag and zoom behavior. Render Milky Way structure and companion galaxies with representations suited to galaxy scale.
3. Define camera mappings and blends at maximum interstellar zoom so the galaxy view appears and resolves smoothly without changing world coordinates. Fade out or omit the generated quasi-sky; no galaxy-scale continuity or positional accuracy is required for it.
4. Add queries for view mode, camera pose and displayed region markers, plus typed actions for supported navigation controls.

**Acceptance:** Zooming out and in preserves relative locations and returns to the same interstellar region. Galaxy rotation and drag affect presentation navigation only. The visual approximation and its limits are documented separately from coordinate correctness.

### Step 8 — Verify determinism, boundaries, presentation and cost

Add headless checks for deterministic generation, stable IDs, valid finite source inputs, separation from the playable volume, fixture placement and system-to-galactic coordinate transforms. Add render/input tests for source aggregation, culling and selection separation. Use deterministic visual scenarios to review sky variety, parallax, source brightness/color, camera transitions and the eventual galaxy transition.

Measure generation latency, memory high-water mark and release rendering cost for representative population sizes before making performance claims. Record seeds, settings, hardware, viewport and build mode with visual/performance results. Keep observational-model caveats and unverified visual behavior explicit.

**Acceptance:** The background remains deterministic and bounded; no quasi-star can enter the playable region; actual systems remain selectable independently of quasi-stars; visual quality has been reviewed at representative zoom levels; and any performance statement is supported by measured workloads.
