# Interstellar starfield and galaxy view

**Status:** Steps 1–5 have implemented coordinate/bounds contracts, deterministic generation, a versioned observational population fit, fixture placeholders and runtime viewpoint-relative starfield cues. The startup profile is explicitly provisional. The bounded play area is spherical for the prototype; its final radius and radial envelope remain open. Multi-system navigation and the galaxy view are deferred features. This guide records design intent and a staged implementation path; it does not authorize work beyond the owner's active task.

## 1. Feature discussion

### Purpose and expected result

The current system view presents empty black space outside of generated game objects. A distant sky population should give the view depth, color and a sense of a larger inhabited galaxy. The player will see a seeded, observation-informed population of unsimulated point sources across the full visual sphere around the playable interstellar region, plus selected larger astronomical features. From different generated systems, the fixed population should appear to shift subtly with viewpoint.

The starfield cannot be only an infinitely distant cubemap. Synthetic background stars need fixed positions and distances in a shared starfield coordinate frame so that changing the active system changes their apparent directions. The renderer uses a finite depth proxy behind in-system content; it does not simulate proper motion or local camera-translation parallax.

### Two sources, one point visual

All systems other than the active one will be represented as points when viewed from within a system. Synthetic background stars and actual systems use the same point-visual path. Their input data differ:

- **Synthetic background stars** are generated global runtime data. Their positions and visual source properties are sampled from a configurable, versioned population model. They are never simulated systems and cannot be selected for travel.
- **Actual systems** provide a compound visual-emittance input derived from their real generated emission sources. Their bodies and internal structure are not individually rendered from another system.

Keep the source types and stable identities distinct in code. The shared visual path should receive the needed point position, apparent intensity and color from a source adapter. Future system marking, inspection and selection can then attach to actual-system identity without duplicating or changing the point renderer. Selection, hover feedback, labels and travel targets are interaction layers over the shared visual cue.

### Global generation and coordinate frame

The synthetic background-star population is generated once for a save/universe, separately from system-specific generation. Later generation of an additional system must not reshuffle the global starfield. Generation should use a global seed, stable generator version and explicit settings, with stable IDs and independently derived random streams. Save behavior must preserve the realized starfield or enough versioned provenance to reproduce it reliably after generator changes.

The game world is set in the Milky Way, in a region adjacent to the space around Earth. At world generation, place the starfield coordinate origin at a seeded, semi-random physical offset from Sol. Store that placement as a starfield-owned value in a fixed right-handed galactic orientation. Its sampling range remains open. The same starfield frame anchors synthetic background stars and known astronomical fixtures.

Starfield positions are authoritative physical offsets from the generated origin, stored in high-precision meters. When multiple systems are introduced, each system's physical position and orientation belong in the shared starfield frame. The current single-system prototype passes `(0, 0, 0)` as its observer position and identity orientation to the starfield feature; do not add a general interstellar-position field to `GeneratedSystem` yet. Calculate each source's view-relative offset by subtracting the observer position in `f64`, normalize it in `f64`, then apply the inverse system-to-starfield orientation before narrowing to renderer coordinates. The frame origin's semi-random placement relative to Sol remains available for known fixtures such as Sol.

System positions may be compressed for the interstellar presentation. Keep that mapping separate from authoritative starfield positions and physical source properties. Systems have point locations in the interstellar view; their visible cue size can encode the dominant source's extent with a separate bounded mapping. This preserves legible differences such as an accretion-disk system versus an ordinary stellar system without turning cue size into map-space occupancy. Exact distance-compression and cue-size curves remain open for visual review. Follow the coordinate-domain and unit discipline in [rendering and navigation](../design/rendering-and-navigation.md) and [scale-robust rendering](scale-robust-rendering-and-distant-object-presentation.md).

### Bounded play area and population distances

The initially playable interstellar region has a hard finite bound. The prototype represents it as a sphere centered on the starfield origin. Its radius and the minimum background gap are inputs; neither has a selected value yet. Synthetic background stars have 3D positions across the full angular sphere and radial distances beyond the playable radius plus the gap. A radial distance distribution is preferred over a single spherical shell so apparent distance and parallax can vary. Synthetic stars remain background sources for the life of the save. Approaching one never promotes it into a generated system. This keeps global starfield generation independent from system generation and avoids the need to create systems that match an already-visible point's appearance.

The play-area radius and synthetic-star distance distribution are intentionally undecided. They must be generation inputs rather than constants tied to one assumed extent. Validate settings and generated positions against the spherical boundary and gap. Changing the region or relevant population settings may require regenerating the starfield as part of global generation.

### Observation-informed population and fixed features

The synthetic background population should draw from a reasonable distribution based on real observations from Earth. It should produce varied apparent brightnesses, colors, distances and directions, including large-scale directional structure. The model's goal is a convincing, reproducible background; it does not claim to be a complete or scientifically exact stellar census. Any observation-derived tuning should define its photometric band and account for the fact that observed samples have selection and visibility limits. Runtime generation must use local/versioned data or fitted distributions, with no online dependency.

Represent notable fixtures separately from the generic point population and anchor them to the same galactic frame. Planned fixtures include Sol (an otherwise unmarked point with an identity indicator on hover), the Milky Way and its companion galaxies, including Andromeda, plus other selected large night-sky features. Extended galaxies and diffuse features may need extended visual representations instead of point sprites. Reserve fixture identities during synthetic-star generation so the population cannot create a duplicate source at the same location.

### Deferred galaxy view

At maximum zoom-out from the future interstellar view, the camera should smoothly transition to a rotatable, draggable Milky Way view. It should show Earth and the coordinate center of the bounded playable region in their correct relative positions, with settled areas, Andromeda and several satellite galaxies also visible. The generated starfield is irrelevant at this scale: it may be omitted and does not need to remain correctly framed. Of the galaxy-view features, only Earth and the playable-region center require an accurate relative placement. Other features can use positions chosen for the galaxy presentation. Zooming inward returns smoothly to the same interstellar region. This is a separate deferred presentation mode, not a requirement for the initial point-field implementation.

Settled areas may also show boundaries or indicators for directions where expansion is blocked. Treat those as strategic map overlays with their own gameplay rules, not as changes to the astronomical background population.

### Constraints

- The background population is static in galactic coordinates. Viewpoint changes create parallax; stellar proper motion is out of scope.
- System-level source motion, source variability and full photometric simulation are out of scope unless later gameplay needs them.
- Synthetic background stars are visual data, not hidden gameplay systems. Only actual systems can be marked, selected or used as travel destinations.
- Population size, distance parameters and view culling must have explicit bounds. Do not infer frame-time or GPU performance from the number of generated entries alone; measure representative release workloads when implementation makes performance claims.
- Shared point rendering does not imply shared identity, data ownership or interaction behavior.

## 2. Implementation step guide

The steps build the distant field first. Actual-system inputs require multi-system data and navigation; the galaxy view follows as a separate deferred mode. Keep each step reviewable, preserve the current M1/M2 boundary, and route supported feature actions and data queries through the shared typed command/query contract described in [technical architecture](../design/technical-architecture.md).

### Step 1 — Define coordinate and bounded-region contracts

1. Define starfield positions and offsets as high-precision physical meters in the fixed right-handed galactic orientation. Record the world-generated vector from Sol to the starfield origin.
2. Represent the playable volume with spherical bounds centered on that origin. Keep its radius and background gap explicit, validated inputs; their numeric values remain open.
3. Keep actual system location data out of `GeneratedSystem` for now. Feed the starfield observer input the prototype value `(0, 0, 0)`; later multi-system work can supply physical locations through the starfield adapter.
4. Keep interstellar display compression and visual cue sizing separate from physical positions and emitter data.

**Implemented contract:** [`starfield.rs`](../../src/starfield.rs) defines starfield-local position/offset types, the Sol-relative origin placement, `StarfieldViewInput` with a zero-position/identity-orientation prototype value and validated spherical bounds. It adds no position field to `GeneratedSystem`.

**Acceptance:** Coordinate values and conversions declare units; the prototype observer is at the starfield origin; the Sol-relative anchor has an explicit vector direction; valid spherical settings keep generated background sources beyond the playable radius and gap; and no general system-position concept is added.

### Step 2 — Add deterministic global sky data and settings

1. Define stable IDs and typed records for generated background stars. Keep them separate from actual-system IDs, future fixture records and ECS render entities.
2. Require settings for population size, spherical bounds, origin distance from Sol, the background distance envelope and fitted-population version. Reject invalid or over-limit inputs before allocation.
3. Use domain-tagged ChaCha8 streams split by generation stage and stable source ID. Step 3 replaces the initial uniform-sphere, uniform-range and log-uniform baseline with Gaia-fitted bins and increments the generator version.
4. Return a generated record containing the global seed, generator version, settings, Sol-relative origin placement, stable-ID-ordered synthetic records and fixed fixture records. The API is independent of system generation; a future save/global-generation owner will retain this result once per save.

**Implemented:** [`starfield/generation.rs`](../../src/starfield/generation.rs) exposes the settings, source records, versioned result and `generate_starfield`. [`starfield/generation/sampling.rs`](../../src/starfield/generation/sampling.rs) derives independent origin/source-stage streams. The population fit is described in Step 3. The source count is capped at one million; no render budget or default source count is implied.

**Acceptance:** Repeating generation with the same seed, settings and version produces identical origin, source and fixture records. Changing population count leaves earlier source IDs and their records unchanged. Every source remains beyond the configured sphere and gap. Generation is bounded and returns useful validation errors.

### Step 3 — Establish population calibration and astronomical fixtures

1. Use a compact fitted model from aggregate Gaia DR3 observations. The committed model stores binned counts only, never Gaia source positions or a runtime catalog dependency. Keep the fit version separate from the generator version.
2. Fit direction from 10-degree Galactic-latitude by 30-degree Galactic-longitude count cells; apparent brightness from Gaia G magnitude bins; color from BP−RP bins; and a broad radial CDF from `distance_gspphot` log-distance bins. Sample uniformly within each selected bin (uniform in `sin(latitude)` within an angular cell). The fitted distance shape is quantile-mapped across the configured physical radial envelope, whose lower bound remains outside the playable sphere and gap.
3. Store the observation band and color semantics explicitly. G is apparent Gaia G-band magnitude, not intrinsic luminosity. BP−RP is an observed color index, not temperature; later presentation maps it to display color. The four distributions are sampled as separate marginals, so the first fit does not preserve color–magnitude or direction–distance correlations. Gaia's spatial selection, completeness, extinction and photometric quality limits make this a visual fit rather than a complete stellar census.
4. Add stable fixed-position fixtures for Sol, the Milky Way center, the Large and Small Magellanic Clouds, Andromeda, M32, M110 and Triangulum. Their catalog positions are expressed as Galactic longitude, latitude and Sol-relative distance, then translated into the save's starfield-origin frame. Each record has an ID distinct from synthetic source IDs and a point/extended placeholder representation. No dedicated fixture rendering is part of this step.
5. Keep fixtures out of synthetic identity allocation. Exact positional overlaps and fixture-specific visual handling are presentation concerns for later work; this step only establishes separate identities and inspectable positions.

**Fit provenance:** Gaia DR3 `gaiadr3.gaia_source`, using the one-million-source random-index slice (`random_index < 1_000_000`), `5 <= phot_g_mean_mag < 20.7`, non-null `bp_rp`, Galactic `l`/`b`, and positive `distance_gspphot` for the distance histogram. Direction counts use 10° latitude and 30° longitude cells. Magnitude bins are 1 mag (the final bin is 20–20.7); color bins are 0.5 BP−RP units truncated to [−1, 6]; distance bins are decades from 10 to 100,000 pc. The data model and its photometric/coordinate fields are in the [Gaia DR3 source-catalog documentation](https://gea.esac.esa.int/archive/documentation/GDR3/Gaia_archive/chap_datamodel/sec_dm_main_source_catalogue/ssec_dm_gaia_source.html). Gaia notes that source selection is spatially nonuniform in its [catalog ingestion documentation](https://gea.esac.esa.int/archive/documentation/GDR3/Catalogue_consolidation/chap_cu9cva/sec_cu9cva_consolidation/ssec_cu9cva_consolidation_ingestion.html). The bins are committed in [`population_fit.rs`](../../src/starfield/generation/population_fit.rs) as fit version 1.

**Fixture provenance:** Galactic directions are from SIMBAD for the [LMC](https://simbad.harvard.edu/simbad/sim-id?Ident=Large+Magellanic+Cloud), [SMC](https://simbad.harvard.edu/simbad/sim-id?Ident=Small+Magellanic+Cloud), [M31](https://simbad.harvard.edu/simbad/sim-id?Ident=Andromeda+Galaxy), [M32](https://simbad.harvard.edu/simbad/sim-id?Ident=M+32) and [M33](https://simbad.cds.unistra.fr/simbad/sim-id?Ident=M+33); M110 uses the [NED Local Group coordinates](https://ned.ipac.caltech.edu/level5/Mateo/table1.html) for NGC 205. Adopted distances are rounded visual anchors: 8 kpc to the Galactic center, 50.62 kpc (LMC), 60.75 kpc (SMC), 778 kpc (M31), 785 kpc (M32), 824 kpc (M110) and 809 kpc (M33). The [Magellanic Cloud distance anchors](https://iopscience.iop.org/article/10.3847/1538-4357/ae5c9e) follow a recent Gaia-based study; M31 is about 778 kpc ([study table](https://www.osti.gov/servlets/purl/1983797)), while M32, M110 and M33 are about 785, 824 and 809 kpc ([satellite-distance table](https://academic.oup.com/view-large/19336670)). These are broad literature-scale visual anchors, not precision navigation claims. The 8 kpc Galactic-center anchor is rounded from the [ESA Milky Way overview](https://www.youtube.com/watch?v=3vDN3yd8D_U). These references can be revisited with the later fixture-visual pass.

**Implemented:** [`generation/population_fit.rs`](../../src/starfield/generation/population_fit.rs) stores the aggregate fitted bins and sampling rules. [`fixtures.rs`](../../src/starfield/fixtures.rs) stores the fixed fixture definitions and translates them from Sol-relative Galactic coordinates into the generated frame. `SyntheticBackgroundStar` stores apparent Gaia G magnitude and BP−RP separately from position; fixtures use a distinct ID type and remain visual placeholders.

**Acceptance:** Seeded examples draw a strong Galactic-plane population with longitude structure, varied G brightness and BP−RP color, and a configurable distance spread. Fixture identities remain separate from synthetic IDs; their Sol-relative positions are stable across save seeds and their translated starfield positions move consistently with the generated origin. No dedicated fixture visuals or real background-star positions are added.

### Step 4 — Build the shared point-source visual path

1. Add a typed source adapter that converts synthetic background-star records into common point-render inputs. Define the same input contract for a future actual-system emittance adapter.
2. Reuse the existing unresolved stellar-point presentation where its color, blending, depth and exposure behavior fit. Keep source-specific calculations outside the shared cue renderer. Use linear-light accumulation and the camera's established exposure/tonemapping path.
3. Render a bounded, culled set of points using shared geometry/buffers or another measured Bevy-supported path. Avoid one heavyweight entity or unique render asset per background point.
4. Define the resolved-object-to-point handoff and offscreen/frustum behavior where applicable. A point should remain stable through zoom and camera transitions without abrupt intensity changes.

**Implemented:** [`screen_space_cues.rs`](../../src/presentation/scene/screen_space_cues.rs) routes existing in-system stellar and unresolved-body cues through the shared renderer. [`screen_space_cues/point_source.rs`](../../src/presentation/scene/screen_space_cues/point_source.rs) defines `PointSourceRenderInput` (renderer-space position, linear RGB, linear intensity and pixel diameter) with stable `SystemBody`, `SyntheticBackgroundStar` and `ActualSystem` identity variants. The synthetic adapter maps Gaia G magnitude to relative linear intensity and BP−RP to a presentation tint; it does not treat the color index as temperature. Its prototype reference is G=10 at intensity 1, with intensity capped at 8 and diameter set to 1 pixel. The actual-system adapter accepts already-aggregated emission values under a distinct `SystemId`.

[`screen_space_cues/mesh.rs`](../../src/presentation/scene/screen_space_cues/mesh.rs) projects each input, rejects invalid or off-frustum cues, builds camera-facing quads in the existing additive unlit mesh and keeps color/intensity accumulation in linear light. A resource accepts current-view candidates with separate maximum candidate-examination and rendered-cue counts, bounding both per-frame CPU scanning and output geometry. The existing resolved-star/point fade and eclipse visibility remain in the system-body adapter. No per-source entity or unique render asset is created.

**Acceptance:** The renderer consumes the shared point input contract and does not depend on synthetic-star identity. One synthetic star and overlapping synthetic stars are prepared as finite linear-light cues and share the same culling, geometry and accumulation path; in-game visual stability and tuning are reviewed after Step 5 supplies generated positions.

### Step 5 — Integrate viewpoint-relative positions and system navigation

1. Project fixed galactic positions relative to the active system through the explicit system-to-galactic transform. Subtract the high-precision view origin before converting to renderer coordinates.
2. Update view-relative directions as the player changes active system or interstellar position. Keep the sky records fixed so only observer position changes.
3. Integrate the distant layer with system camera transitions, visibility, selection rays and existing unresolved-body cues. Keep background objects behind in-system render content and avoid interference with body picking.
4. Use the temporary origin mapping for the single-system development build until the interstellar map exists.

**Implemented:** [`starfield_view.rs`](../../src/presentation/scene/starfield_view.rs) builds a static 18-by-36 angular index from presentation-retained positions and the active `StarfieldViewInput`. It updates only cells intersecting the camera view cone, then subtracts the observer position and applies the inverse system orientation in `f64` before constructing bounded point inputs. Per-frame candidate and rendered-cue limits come from `StarfieldPresentationSettings`. Retained records stay fixed; changing the active-system view calls `StarfieldViewConfig::set_view_input`, rebuilding the index only when the view changes.

Renderer positions use a camera-relative depth proxy placed beyond the current system bodies and within the camera's far plane. This depth is a presentation value; physical source positions determine their direction and the parallax between active systems. Camera rotation follows the starfield in system coordinates. The system-body picking path still receives only body candidates.

`main.rs` generates the starfield once from a seed domain separate from system-generation streams and passes the prototype zero-origin view into `SystemScenePlugin`. The clearly provisional startup profile uses a 10 pc playable radius, 5 pc background gap, 15 pc–100,000 pc radial envelope and 24,000 generated candidates. Presentation maps G=10 to linear intensity 100 (a five-magnitude/100x lift over the first pass), caps intensity at 800, and discards sources below 0.01 intensity while constructing the runtime view cache. This retains sources through approximately G=20, leaving about 17,400 of 24,000 records under the fitted magnitude distribution. The runtime view then examines at most 24,000 candidates and renders at most 12,000 cues per frame. These values are tuning inputs for early presentation work, not permanent world limits. The cull is based on the configured apparent-magnitude presentation mapping; synthetic positions and Gaia apparent magnitudes remain independent fitted properties, so this is not a physical inverse-square brightness update across the playable volume. Fixture records remain placeholders and are not rendered in this step. No visual capture or release performance measurement was performed.

**Acceptance:** The current prototype renders a seeded angular starfield from the zero-origin view. Startup retains only sources meeting the configured presentation visibility floor. Changing an active-system position/orientation through the starfield view input changes retained-source directions while leaving the retained records fixed. The shared cue layer stays behind system content, obeys bounded candidate/output budgets and remains outside body picking. Visual appearance and performance still need review with a running game.

### Step 6 — Expose supported queries, controls and actual-system inputs

This step depends on multi-system generation and navigation. Add the actual-system emittance adapter to the shared point path using all supported generated emission sources, including stellar and disk emission where present. Convert their aggregate visible contribution into the same point input used by synthetic background stars, with a defined color/intensity mapping. Keep the system's stable ID available alongside the visual input.

Expose supported population settings, generation state and inspectable point/source data through the shared typed action/query contract and development HTTP allowlist. Add marking, hover identity, selection and quick-travel actions for actual systems through that same contract. Keep these affordances separate from the shared point rendering code. Document new development shortcuts in the [key-toggle reference](../dev-key-toggles.md) if any are added.

**Acceptance:** A synthetic background star and an actual system use the same point rendering path but remain distinguishable in inspection and identity. Actual-system markers, selection and travel target only real systems. Ordinary controls, scenarios and live commands share validation and behavior.

### Step 7 — Add the deferred galaxy-scale view

1. Place Earth and the coordinate center of the bounded playable region using their required relative positions. Place settled areas, galaxy fixtures and any settled-space boundaries or blocked-direction indicators for the galaxy presentation without requiring positional agreement with the starfield.
2. Implement a separate galaxy presentation state with rotate, drag and zoom behavior. Render Milky Way structure and companion galaxies with representations suited to galaxy scale.
3. Define camera mappings and blends at maximum interstellar zoom so the galaxy view appears and resolves smoothly without changing world coordinates. Fade out or omit the generated starfield; no galaxy-scale continuity or positional accuracy is required for it.
4. Add queries for view mode, camera pose and displayed region markers, plus typed actions for supported navigation controls.

**Acceptance:** Zooming out and in preserves relative locations and returns to the same interstellar region. Galaxy rotation and drag affect presentation navigation only. The visual approximation and its limits are documented separately from coordinate correctness.

### Step 8 — Verify determinism, boundaries, presentation and cost

Add headless checks for deterministic generation, stable IDs, valid finite source inputs, separation from the playable volume, fixture placement and system-to-galactic coordinate transforms. Add render/input tests for source aggregation, culling and selection separation. Use deterministic visual scenarios to review sky variety, parallax, source brightness/color, camera transitions and the eventual galaxy transition.

Measure generation latency, memory high-water mark and release rendering cost for representative population sizes before making performance claims. Record seeds, settings, hardware, viewport and build mode with visual/performance results. Keep observational-model caveats and unverified visual behavior explicit.

**Acceptance:** The background remains deterministic and bounded; no synthetic background star can enter the playable region; actual systems remain selectable independently of synthetic stars; visual quality has been reviewed at representative zoom levels; and any performance statement is supported by measured workloads.
