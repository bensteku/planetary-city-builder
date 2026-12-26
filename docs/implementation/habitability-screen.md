# Potential habitability screen

## Purpose and scope

This guide describes a first-pass, deterministic screen for locations where a stable planetary orbit could receive a useful amount of stellar energy. It produces an overview overlay and a rough screening result for generated planets. The screen is deliberately necessary-but-not-sufficient: passing it means only that the orbit is within an approximate stable family and its sampled mean bolometric flux is within configured bounds.

The first version does not simulate atmosphere, heat capacity, oceans, seasons, runaway greenhouse or ice-albedo feedback, stellar spectra, or biological limits. It does not decide whether life exists. A later climate stage can evaluate only planets that pass this cheap screen.

The display hotkey is **H**. H switches between the normal system view and the potential-habitability overlay. Cells passing both orbital-stability and mean-flux checks are green, with saturation and opacity strongest near the flux-band midpoint. Stable cells outside the flux interval are yellow and fade with logarithmic flux distance from the nearest bound. Flux-qualified cells outside the stable annulus are red and fade with physical distance from the nearest stable radius. Cells failing both checks are transparent. Only green cells count as potentially habitable. It is intended for the system overview. The stored mode may remain enabled while focused, with rendering suppressed until overview returns.

## Grid and orbit-family model

An orbital family is an approximate stable-orbit domain with a center, a reference plane, and an allowed interval of semimajor axes. Examples are an S-type family centered on one star and a P-type family centered on a binary barycenter. Hierarchical triples can have more than one candidate family at different levels. These are separate maps; they may overlap in the system view.

The family is rasterized in its own two-dimensional orbital plane. The grid is a regular square array, not a set of orbital rings. For a grid with `N` cells per side and half-extent `R` metres, cell `(ix, iy)` has a physical offset from the family center:

```text
x = -R + (ix + 0.5) * (2R / N)
y = -R + (iy + 0.5) * (2R / N)
r = sqrt(x*x + y*y)
```

The reference orbit for a cell is a circular orbit with semimajor axis `a = r`. The cell is inside the family’s stability band when `a_min <= r <= a_max`. Thus a continuous allowed radial interval becomes an annulus when viewed in the square raster. The square boundary is only a storage and presentation shape; cells outside the annulus are rejected by the radial test. Finer grids make the annulus look rounder.

```text
Grid cell meaning (viewed from above; not to scale)

+-------------------+
| . . H H H . . .   |   . = fails both stability and flux checks
| . H H H H H . .   |   H = passes both checks (green)
| H H . . . H H .   |   Y = stable only (yellow); R = flux only (red)
| H . . * . . H .   |   * = family center (star or barycenter)
| H H . . . H H .   |   Color opacity fades with distance from the failed threshold.
| . H H H H H . .   |
+-------------------+
```

Use a bounded, configurable `cells_per_side` per family. The current default is 128 and the maximum is 256, giving each map at most 65,536 cells; the minimum is 8. Derive cell width from the family extent instead of assigning one global physical cell width: each local map then gets comparable visual detail without requiring one huge raster for a wide hierarchical system. Set the extent to cover the permitted family radius plus the largest supported eccentric-orbit excursion if planet scores sample actual orbital positions. Keep the resolution and the stellar phase sample budget as separate settings.

For presentation, keep rendering resolution independent of the authoritative flux grid. Each family uses the same flat two-triangle carrier plane, while a family-specific material samples its mean-flux texture and evaluates the radial stability band per fragment. The fragment shader bilinearly combines finite authoritative samples, then uses screen derivatives to antialias the flux and stability boundaries. This makes the visible edge quality follow the viewport resolution without adding physical flux samples or changing queried grid resolution. Both-pass fragments use green whose saturation and opacity rise toward the logarithmic flux-band midpoint. Stable-only fragments use yellow whose opacity decays with `log1p(flux_earth)` distance from the nearest configured bound. Flux-only fragments use red whose opacity decays with distance from the nearest stable-annulus edge; the fade distance is at least one screen pixel mapped into the family plane. Fragments failing both checks are transparent. Only both-pass cells count as potentially habitable. The fragment shader inverts the selected radial display mapping to recover physical family-plane coordinates, so the quad stays aligned with orbit indicators in adaptive, presentation and physical scale modes. In Presentation mode, it also interpolates the existing per-orbit lane-clearance multipliers over physical orbital radius, so the field follows the same expanded orbit layout. These clearance values only warp display coordinates; they do not change the physical grid. Adaptive context spacing remains a uniform family transform.

The screen needs to enumerate every stable family independently of generated planet count or the randomly selected architecture. Reuse the stability calculations in `src/universe/generation/planet_zones.rs`, but extract their shared bound calculations from `choose_planet_orbit_parent`. The existing chooser selects a family for planet generation; it is not the family inventory. Return no family when a candidate’s configured and stable ranges do not intersect. A system with zero planets can still have a useful screen.

Use the existing approximate circumstellar and circumbarycentric limits, including the outer-companion restriction for a hierarchical triple. This is a game-oriented stability band, not an N-body guarantee. Treat a circular cell radius as a reference semimajor axis. For generated planets, apply the same family bounds and eccentricity margin to the planet’s full orbit before reporting it as stable.

## Energy test for moving stars

For every candidate family, evaluate each raster cell at its 3D system position while holding its local `(x, y)` offset fixed in the family plane. At each deterministic stellar phase configuration, evaluate the hierarchy’s star and frame/body orbits analytically, then sum the bolometric flux from every star:

```text
F(cell, phase) = sum over stars i of L_i / (4 * pi * distance_i(cell, phase)^2)
F_mean(cell)   = arithmetic mean of F(cell, phase) over the phase samples
F_earth        = SOLAR_LUMINOSITY_W / (4 * pi * ASTRONOMICAL_UNIT_M^2)
F_mean_earth   = F_mean / F_earth
```

Use Earth-equivalent bolometric flux for thresholds so settings are readable and do not depend on coordinate scale. Every input to the inverse-square calculation is in physical metres and watts. The cell’s stored/display values should say explicitly that flux is in Earth-equivalent units.

Use a bounded, deterministic phase ensemble. A practical first implementation is a small low-discrepancy sequence over the mean-anomaly phase of each moving stellar orbit (body and frame orbits), with fixed ordering and no runtime clock or render-frame dependence. Reuse the existing analytic orbit evaluation rather than implementing a second Kepler solver. The ensemble approximates a long-term average over hierarchy phases; it is not a chronology or a climate model. Its sample count is a tuning setting and must be included in the screen metadata.

The initial map classification is:

```text
potential_cell = stable_circular_reference_radius
                 AND min_mean_flux_earth <= F_mean_earth <= max_mean_flux_earth
```

This intentionally averages away hot/cold excursions. A brief binary-star pulse can be hidden by the mean, and a high sample count does not make the screen a climate simulation. Do not add a temporal threshold, runaway-process model, or temperature overlay in this feature. Record this limitation in the data/API description so clients call the result “potential” habitability.

The flux grid must retain enough information to score candidate orbits, including cells whose radius is outside the stable *circular-reference* annulus. Keep the flux value (or an equivalent compact in-range bit plus value when needed for diagnostics) separate from the display mask. Stability is a property of a candidate orbit, not an individual point along an eccentric orbit.

## Planet screening

For each generated planet, retain its selected family identity and evaluate its orbital elements against that family’s stability rule. If the orbit is stable, sample the planet’s mean anomaly at evenly spaced points. Map each position into the family plane’s grid and read the precomputed `F_mean_earth`; compute the fraction of samples whose mean flux falls inside the configured interval. This is the planet’s `orbit_flux_coverage`.

The reported screen result should include the stable-family result and the coverage fraction as separate values. Do not silently interpret an eccentric planet’s trajectory as “the fraction of green pixels”: green pixels use the circular-reference stability mask, while the candidate’s stability applies to its full semimajor axis/eccentricity. The first implementation reports the numeric ratio without inventing a second pass/fail threshold. Do not use the ratio to claim climate viability.

The family grid is two-dimensional. For an inclined orbit, project sampled positions onto the family plane for grid lookup; this is a deliberate approximation. If projected points fall outside the grid, count them as outside the flux band rather than clamping them to an edge. A later refinement can use an orbit-specific 3D flux integration for finalists.

## Data ownership, settings and versioning

Keep the screen as generated domain data, separate from Bevy render entities. Add cohesive model types under the universe model, for example:

- `HabitabilityScreenSettings`: cells per side, stellar phase sample count, and minimum and maximum mean flux in Earth-equivalent units.
- `HabitabilityScreen`: algorithm version, effective settings, family grids and generated-planet assessments.
- `OrbitalFamilyScreen`: stable family ID/kind, host body or frame ID, local plane/reference, stable semimajor-axis interval in metres, grid extent in metres, and cell data.
- `HabitabilityCell`: mean bolometric flux in Earth-equivalent units and/or compact classification flags.
- `PlanetHabitabilityAssessment`: planet ID, family ID, full-orbit stability result and flux coverage fraction.

Use the repository’s stable `BodyId` and `OrbitalFrameId` in family references. Do not use transient ECS entity IDs as serialized identities. Keep all physical distances in metres; keep angles in radians; keep luminosity in watts. Give every display scale factor a definition-site comment naming its input and output coordinate units, and convert physical metres before applying a display-domain factor.

Add the settings as an explicit generation setting with validation and resolved values, following the existing `GenerationConfig` / `ResolvedGenerationConfig` pattern. Bound all dimensions and sample counts so the worst-case work and memory are known. Do not add a temperature setting. The exact starting flux bounds should be agreed as tuning values; keep them data-driven rather than burying them in the classifier. Keep planet flux coverage as a reported score until a separate pass/fail policy is agreed.

Build the screen in `generate_system` after stars and orbital frames are complete. Enumerate families and compute cell fluxes before or alongside planet generation; compute per-planet assessments after generated planet orbits are available. This must not depend on `planet_count > 0`. Keep the output deterministic for the same normalized config and generator/model versions.

If the generated screen is serialized with `GeneratedSystem`, update generated snapshot handling in `src/universe/snapshot.rs`. The current snapshot schema is version 4. Version 3 and earlier snapshots are explicitly rejected because they do not contain the derived screen; no migration is provided. Bump the generator version when generated output changes and keep a separate screen algorithm version so tuning and interpretation can be inspected.

At installation, move the screen into a read-only domain resource or another existing owned runtime container that can be read by presentation and inspection code. Do not copy the full grid per frame. System regeneration replaces it together with the generated system.

The installed `HabitabilityScreenRuntime` owns the current screen and exposes it through an immutable accessor. Star and frame edits queue a full rebuild on one coalescing worker; planet-orbit edits queue only fresh planet assessments. The previous screen remains available while work runs, and `game.inspect.system.habitability_screen_freshness` reports `current`, `recomputing` or `failed`, with an error string when rebuilding fails. A newer edit supersedes any queued request, and results from older in-flight work are discarded.

## Invalidation after development edits

Generated data is a cache of the current physical system. Recompute it only after relevant edits, not every frame. Recompute family bounds and grid flux when an edit changes stellar mass/radius/luminosity or stellar hierarchy motion; then refresh planet assessments. The existing shared actions that can affect this include:

- `SetStarLuminosity` (flux).
- `SetBodyMass` (stellar mass, derived luminosity/radius when not overridden, frame masses and orbit reconstruction).
- `SetBodyRadius` for stars (the current circumstellar inner bound uses host radius).
- `SetBodyOrbit`, `SetFrameOrbit` and `SetFramePairOrbit` (stellar phases and family stability).
- `RegenerateSystem` (replace all screen data).

For body edits, only mark the screen dirty when the edited body is a star or when it changes an orbit source used by the families. Reuse the existing action executor and validation path. Recompute at the action/update boundary or queue a bounded recalculation; never do the full grid loop in the render system. The first implementation can recompute synchronously if profiling shows the bounded worst case is acceptable. If not, retain the previous screen until a generation job completes and clearly mark it stale in inspection data.

## Presentation and controls

Add a dedicated scene module for the overlay rather than expanding `orbit_visuals.rs` into a catch-all. Use one shared planar carrier mesh, one flux texture and one material per family, with no per-cell ECS entities. Evaluate the stored field in the fragment shader rather than triggering more stellar phase evaluations. Rebuild family textures and materials when a system is generated or the screen is invalidated; changing H should only change visibility. Scale transitions update the shader mapping and family transform without rebuilding the carrier mesh. Do not regenerate the authoritative grid when the overlay is hidden.

Place each family plane at its current displayed center and orient it to the family plane. Use the same orbit/display-scale curve used for orbit visuals and invert it per fragment to recover physical sample coordinates. Apply context-spacing changes through the family transform. Keep the physical grid data unwarped; display mapping is presentation-only. Hide the overlay outside the overview and when ordinary UI overlays are hidden, unless a later UI design intentionally changes those conditions.

Add a typed `ToggleHabitabilityOverlay` action to `GameAction`. Bind H in `src/presentation/scene/input.rs` by queueing that action. Apply it in the normal action executor so keyboard, offline scenarios and the live interface share the same state transition. Store only an enabled/disabled mode; no temperature mode or cycle is needed. The action payload schema moved from version 3 to version 4 for this action, and scenario/request fixtures use version 4.

Update `docs/dev-key-toggles.md` in the same code change with H, its conditions and effect. Extend `game.inspect` with enabled state, algorithm/model version, generation freshness, family summaries and planet assessment summaries. Add a read-only, allowlisted query such as `game.habitability` for bounded family-grid slices rather than putting every cell into an unbounded inspection response. Include schema version validation and a maximum requested cell count. Update `game.describe`, command documentation and scenario examples.

The query should expose physical grid extent and resolution, family identity, stable interval, flux units/range, phase sample count, and cell values/classifications. It must not expose generic ECS mutation or arbitrary resource access. H remains presentation state; the query must inspect it through the same state owned by the shared action executor.

## Coding sequence

1. **Record the baseline and source boundaries.** Read `DESIGN.md`, the world-generation/rendering/technical-architecture pages, the compact `docs/command-control.md` index, any action reference relevant to the change, the toggle reference and the current snapshot implementation. Inspect the complete files before editing and record the affected Rust file sizes. Preserve existing workspace changes.
2. **Add model/settings types.** Create cohesive universe model modules for settings, family grids and planet assessments. Re-export only the public domain types needed by generation/runtime. Add validation and serde behavior consistent with other generation settings. Document units on every field.
3. **Extract stable-family enumeration.** In `planet_zones.rs`, factor the existing circumstellar and circumbarycentric bound calculations into helpers. Add an enumerator that returns every valid family for the star/frame hierarchy, including the appropriate triple outer-companion limits. Keep `choose_planet_orbit_parent` behavior intact by having it select from the same candidates. Add stable family IDs based on body/frame IDs.
4. **Implement deterministic raster/flux evaluation.** Add a headless generation module that creates bounded regular square grids, evaluates cell-center flux in physical coordinates across the deterministic stellar phase ensemble, normalizes by Earth flux, and records the independent stability and flux classifications. Reuse analytic orbit functions. Validate finite distances and flux; a sample inside a star must not produce a green cell. Avoid per-cell heap allocation.
5. **Integrate the generation pipeline.** In `generate_system`, build all family screens after stars/frames are ready, including no-planet systems. After planet orbits are generated, compute stable-family and orbit-flux-coverage assessments. Keep ordering, seed use and output deterministic. Add the field to `GeneratedSystem` and update snapshot schema/migration policy and generator/screen versions.
6. **Install data and handle edits.** Add the generated screen to an owned read-only runtime resource. Replace it on regeneration. Add one invalidation/recompute path for star and orbit edits; do not put work in the per-frame update chain. Make stale state observable if computation is deferred.
7. **Add the presentation overlay.** Create a focused overlay module with a shared planar carrier, per-family mean-flux textures and a fragment material. Map family centers/planes through the overview display transform, preserve smooth screen-space boundaries at all zoom levels, respect H and UI visibility, and rebuild field assets only on data changes. Confirm coordinate conversion explicitly from metres to display units before any display scaling.
8. **Wire H and shared inspection.** Add the typed action and executor state transition, bind H to the action queue, update the keyboard reference, bump the action schema from 3, and expose toggle state and screen data through `game.inspect`, bounded `game.habitability`, and `game.describe`. Update command docs and scenario examples.
9. **Verify headless math and integration.** Add deterministic unit tests for family enumeration, radial annulus classification, flux normalization, all-source binary/triple flux, phase sampling, boundary cells, eccentric-orbit coverage, invalid values and regeneration/edit invalidation. Exercise the action through keyboard-equivalent queued actions, offline scenarios and dev-control RPC. Run formatting, checks, tests and clippy with `-j1`.
10. **Measure and review visually.** In release mode, record generation time and memory for representative single, binary and triple systems at minimum/default/maximum settings; report the actual cell/family/sample counts. Confirm no per-frame grid calculation. After obtaining current-turn capture authorization, follow `docs/capture-handbook.md` and inspect the overview overlay using `game.capture`; without capture authorization, limit visual claims to code-level review and report that limit.
11. **Update implementation documentation.** Record selected flux defaults, coverage policy, display conditions, observed performance and any remaining approximations in this guide or the relevant milestone report. Keep claims tied to measured checks.

## Acceptance criteria

- Every generated system receives a deterministic screen after stellar generation, including systems with no planets.
- The model includes every stable family supported by the hierarchy, not only the family selected for generated planets.
- Every cell uses the same physical flux calculation for all stars and a deterministic phase ensemble; no frame-time or sandbox-clock dependence enters generation.
- The square grid’s radial mask matches the family’s approximate stable semimajor-axis interval. The overlay is recognizably annular for a single static star and supports separate S/P families in multi-star systems.
- Planet assessments report family stability separately from the fraction of sampled orbit positions whose precomputed mean flux is in range.
- H toggles the overlay through `GameAction`; keyboard, scenarios and `game.action` reach the same executor. Inspection and bounded grid queries expose the supported data.
- Stellar and orbit edits cannot leave an apparently current stale screen. No full-grid work runs every frame.
- Worst-case cells, phase samples, memory and generation latency are bounded and measured before choosing final defaults.
- The UI labels the result as potential habitability and makes no climate or life guarantee.

## Known trade-offs and later work

The average-flux screen intentionally loses pulse duration and temporal correlation. It treats all stellar luminosity as bolometric and uses approximate empirical stability bounds. A 2D family map flattens inclined candidate orbits. Display interpolation smooths contours between physical samples and can visually imply more precision than the authoritative grid contains. These shortcuts are suitable for an early game filter and an overview visualization, but they are not enough to establish persistent surface water.

A later climate pass can run only for stable candidates with adequate flux coverage. That pass can inspect actual orbital trajectories, stellar variability, flux extremes and durations, atmosphere/ocean heat storage and runaway thresholds. Keep those calculations downstream so cold, distant rejected candidates do not incur climate-model cost.
