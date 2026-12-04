# Satellite systems, minor bodies and rings

**Status** — Owner-directed design proposal. This document records the current design discussion; it is not, by itself, authorization to implement the features.

**Purpose** — Define a direction for generating major moons, adding small irregular satellites, and rendering planetary rings across system and close-up views. Keep generated world data deterministic and inspectable, and keep runtime orbital motion analytic.

This proposal complements [world generation](design/world-generation.md), [rendering and navigation](design/rendering-and-navigation.md), [technical architecture](design/technical-architecture.md), and the [typed command and inspection contract](command-control.md). Those documents remain authoritative for project-wide invariants.

## 1. Goals and boundaries

The features should make giant-planet systems feel populated and varied, make very small irregular moons worth inspecting at close range, and give rings a convincing appearance at several zoom levels.

**DECIDED.**

- Major-moon abundance is determined per host planet from a physical satellite-mass budget. Remove the current system-wide moon-count target and round-robin allocation.
- Major moons should usually be present, most gas giants should produce a few, and higher counts should become progressively rarer. Seven or eight should remain possible, exceptional outcomes. A typical giant should not accumulate many Titan-scale moons.
- Regular major-moon orbits should follow the host's equatorial plane, defined by its spin pole. This is also the ring plane.
- Minor-body generation is conceptually independent of gas giants and should be reusable for small bodies around rocky planets later.
- Minor bodies are inspected in a system-view close-up. They do not have a landable or tiled surface.
- Ring geometry scales with its parent body in adaptive and exaggerated system views. The first visual pass allows major moons to overlap the rings; evaluate the result visually before adding moon-driven ring gaps or other interactions.
- No runtime N-body simulation or one-ECS-entity-per-ring-particle model is planned.
- Major-moon atmospheres are deferred until the solid-world atmosphere work. They are not required for this feature.

**PROVISIONAL.** Use generation-time calculations, compact versioned records and deterministic runtime evaluation. Prefer a visually legible result when a scientific approximation conflicts with the desired presentation.

## 2. Current implementation baseline

The generator currently samples a system-wide moon count from a uniform range, calculates stable moon-orbit annuli for eligible planets, then distributes the requested count among them. It has caps of four moons per planet and sixteen per system. Generated moon radii currently come from broad profile ranges, approximately 0.08–0.5 Earth radii. Moon orbits inherit the planet's orbit plane rather than the planet's spin/equatorial plane.

Relevant implementation areas include:

- `src/universe/generation/moons.rs` — system count, stable capacities, host allocation, moon properties and orbit assignment.
- `src/universe/generation/orbit_layout.rs` — Roche, Hill-sphere and orbit-spacing bounds.
- `src/universe/model/generation/config.rs` and `profiles.rs` — current system-wide count and moon-size settings.
- `src/universe/model/celestial.rs` — body kind, physical values, spin and orbit records; no current shape or ring record.
- `src/presentation/display_scale.rs`, `src/presentation/scene/navigation.rs` and `src/presentation/scene/setup.rs` — display mapping, focus behavior and sphere proxies.
- `src/presentation/remote/inspection.rs` — read-only `game.inspect` body and presentation data.

The system already evaluates hierarchical Keplerian orbits analytically and records a spin pole in system coordinates. The current moon focus frames a moon together with its parent; a minor-body close-up must extend that context to nearby siblings and distant light sources. The new design should build on the existing orbit and identity contracts. A generated system is versioned, and random streams are keyed by stable paths and generation stages; new sampling should follow that pattern so unrelated generation changes do not perturb existing traits.

## 3. Major moons: per-host mass budgets

### 3.1 Budget model

**DECIDED.** The number of major moons should emerge from a budget for each host, rather than from a system-wide count. The budget should be derived primarily from the host planet's physical attributes, especially its mass. Larger planets should generally support more total satellite mass and therefore tend to produce more major moons.

**PROVISIONAL scientific prior.** Regular giant-planet satellite systems in the Solar System have a total satellite mass on the order of 10^-4 of the host mass; Jupiter's regular satellite system is about 2 × 10^-4. Treat this as a broad prior for the budget fraction, not a universal law or a hard ceiling. Exoplanet satellite systems are not yet measured well enough to claim a precise universal distribution. A seeded spread around the prior leaves room for unusual systems; a bounded visual-tuning factor may widen that spread if the generated results are too uniform.

Reference: [regular satellite mass ratios and formation](https://academic.oup.com/mnras/article/488/1/1005/5528632).

The literature constrains total satellite-system mass more directly than the number of major moons. Therefore, tune the mass budget and the per-moon mass distribution together against the desired generated outcomes. The budget-to-count relationship is not expected to be linear or one-size-fits-all.

### 3.2 Sampling sequence

**PROVISIONAL.** A generation pass can follow this order:

1. Select eligible parent planets. Apply the major-moon budget to gas giants first. Keep other host rules independently tunable so later rocky-planet satellites do not depend on gas-giant logic.
2. Derive a stable orbital annulus from host mass and radius, the host's orbit within the system, the stellar environment and candidate satellite sizes. The Roche boundary and a stable fraction of the Hill sphere remain relevant constraints.
3. Draw a seeded total satellite-mass budget from the host mass and a sampled budget fraction.
4. Sample individual major-moon masses from a non-uniform, bounded distribution, subtracting each accepted body's mass from the remaining budget. Convert each mass to a radius using its generated composition/density.
5. Continue until the remaining budget cannot support another major moon, the stable orbital capacity is reached, or a conservative per-host safety bound is reached. Leave unused mass when the remaining budget is too small; do not create arbitrarily tiny objects just to consume every last kilogram.
6. Assign orbital slots among the stable annulus with adequate spacing. Keep moon orbital planes aligned with the host equator in the first version; add a small inclination spread only if later review supports it.
7. Validate that generated masses do not exceed the sampled budget, radii and orbits are finite, and the set of orbits fits the stable annulus.

The candidate-mass distribution is a major tuning control. It should permit a few large moons, several smaller major moons, and rare high-count systems without routinely filling one host with many Titan-sized bodies. Existing moon-radius profile ranges should be reconsidered as part of this work; simply increasing the old cap while retaining the old size sampler would not meet the budget goal.

The major-moon budget describes the regular satellite population. The many much smaller ring particles are handled by the ring renderer and do not become generated moon records. Minor moons have their own population settings and should not spend a meaningful share of the major-moon budget.

### 3.3 Desired population outcomes

**DECIDED target behavior; numeric frequencies remain OPEN.**

- A gas giant has a high chance of at least one major moon and a small chance of none.
- Multiple major moons are common.
- Most hosts should fall in the low single digits; frequency should decline sharply beyond four.
- Five-moon systems occur occasionally; seven- or eight-moon systems are possible but rare.
- More massive gas giants should show a tendency toward more major moons through their larger budget.
- A high-mass host can still produce few large moons, while a lower-mass host can produce several smaller ones.

Evaluate these outcomes across a reproducible batch of generated systems. Tune a mass-budget distribution and moon mass spectrum rather than imposing a fixed count table.

### 3.4 Configuration, caps and compatibility

**DECIDED.** Abolish the user-facing system-wide moon-count range. Replace it with explicit per-host budget and mass-spectrum controls, with profile defaults and validated overrides where useful. Do not retain a low global count quota that suppresses the requested population.

Keep bounded generation and memory safeguards. A derived maximum based on supported planets and per-host limits is acceptable as a safety bound, but it should not act as the population distribution. Revisit `MAX_MOONS_PER_PLANET`, `MAX_MOONS_PER_SYSTEM`, configuration validation and capacity planning together. A selected mass budget must not fail generation just because its desired count exceeds available stable orbits; generate only what fits and report unused budget in inspectable output.

Changing the generator's sampling rules changes seeded results. Update the generator version and keep new random stages keyed independently by stable host/body identity and stage. Include the sampled budget, budget fraction, generated moon masses, and any unused remainder in read-only inspection so results can be evaluated.

## 4. Minor moons: deterministic freeform bodies

### 4.1 Body class and generation

**DECIDED.** Minor moons are a new body class, not a presentation-scale label for existing major moons. They should generally be small, ovaloid objects with broad, distinctive deformations enabled by their weak self-gravity. Pan is one possible outcome, not the general template. Its approximately 27 km diameter and prominent equatorial ridge are useful scale and morphology references. [NASA describes Pan's size, Encke Gap orbit and ridge](https://science.nasa.gov/saturn/moons/pan/).

**PROVISIONAL.** Build a shape family that can produce different silhouettes: elongated or flattened bodies, asymmetry, broad lobes, angular or indented regions, and, for some ring-associated bodies, an accreted equatorial ridge. Shape variation should be structured at the body scale; fine random noise alone will not make a convincing irregular moon.

The body should have stable identity, parent, physical size/mass/composition, analytical orbit, and a compact shape description. Minor-body rules should be host-agnostic so they can later apply to rocky planets as well as gas giants. They must not imply that all generated small bodies are landable worlds.

### 4.2 Compact shape data and rendering

**DECIDED.** Store enough seed/versioned data to reconstruct the same shape when the moon is revisited. Do not persist a large unique mesh for every generated minor moon as the authoritative representation.

**PROVISIONAL.** The compact record should include at least a shape seed and shape-generator version; additional low-dimensional parameters may be stored if they help keep reconstruction stable across algorithm changes. Generate a mesh deterministically on demand, cache it while useful, and allow it to be rebuilt after cache eviction. Use appropriate mesh LODs for the close-up. Treat the record's nominal radius as a volume-equivalent physical radius, with shape deformation bounded so it does not create self-intersections or pathological mass/volume estimates.

The generation seed determines the shape, independent of visit order. Rotation may be assigned randomly on each close-up visit as an initial presentation choice; it must not alter the body's analytical orbit. If visual scenarios need reproducible captures, expose or seed the chosen visit orientation instead of using an uninspectable process-random value.

### 4.3 Close-up navigation

**DECIDED.**

- Minor bodies remain in the system-view interaction domain: there is no landing, surface tiling or surface exploration.
- In ordinary adaptive and exaggerated system views, minor bodies may be visually inflated to make them selectable and readable. Preserve a clear qualitative size difference between minor bodies, major moons and their host; exact overview scale is not required.
- Selecting/focusing the body may enter a dedicated close-up scale where the camera can frame the whole object. A Pan-sized body should be viewable in roughly a 40 km field of view.
- Once in close-up, render the minor body at physical scale. If the view spans roughly 30–40 km, the host planet and any other visible bodies must have the size they would physically have relative to that field of view. The host may fill or extend beyond the background view; do not shrink it to keep the whole planet visible.
- Keep other bodies in the same host planet-system available in close-up. Evaluate sibling major and minor moons at the current sandbox time and render those that are nearby and visible at their physical relative scales. They must not inherit the overview exaggeration.
- Keep the system's star or stars visible at approximately their physically projected scale. Use the actual star representation if precision and performance allow; otherwise use a distant point/disc/light placeholder whose apparent size and placement are derived from the physical system view.
- The supported way to leave the close-up is to zoom back out to the ordinary system minimum/overview. Do not require detailed rendering or motion for this body at all intermediate microscopic scales elsewhere in the system.
- Orbital position remains tied to the host through the analytical orbit and simulation time. A body can be followed while it moves without an N-body solve.

Use a body-relative/local camera frame for kilometer-scale precision, but retain the host-system context rather than rendering the selected body in isolation. Transform the host, visible sibling satellites and distant star sources into that frame from their physical positions at the current simulation time. Use camera-relative coordinates and culling to bound work. Blend the overview's minor-body exaggeration into the metric close-up without a visible scale pop; preserve the selected body's identity and return path.

The close-up therefore has two distinct presentation rules: overview scale may exaggerate a minor body while retaining a qualitative hierarchy; close-up scale is physically coherent across the selected body, its host, visible satellites and stellar sources.

### 4.4 Population controls

**OPEN.** Choose the minor-body radius range, count distribution per host, frequency of different shape families, composition/density profiles, and amount of overview-size exaggeration. Phobos, Deimos and Pan suggest a useful initial scale of kilometer-to-tens-of-kilometers bodies, but do not determine the complete distribution. These controls should be independent of the major-moon budget and should keep the rendered/selected population bounded.

## 5. Ring systems

### 5.1 Data and orientation

**PROVISIONAL.** Generate ring systems as host-level data, initially for gas giants. A ring record should describe a seeded radial optical-depth/material profile, inner and outer extents, broad bands and gaps, and any parameters needed by the renderer. Ring particles remain an implicit visual population, not individual authoritative bodies.

Align the ring plane with the host planet's equator, using its spin pole. Ring dimensions follow the parent body's scale mapping in adaptive and exaggerated views so the ring structure remains part of the planet's overall silhouette. In physical-scale views, use the physical ring radii. Keep the system's orbital and presentation transforms consistent so moons and rings do not drift apart as scale mode changes.

Ring occurrence probability, radial profile families, composition mix and exact size ranges remain OPEN. Saturn's rings are a reference for strong divisions and a thin disk, not a required template for every generated system. Their particles range from smaller than sand to mountain-sized, while the main rings are typically about 10 m thick. [NASA's Cassini overview](https://science.nasa.gov/mission/cassini/science/rings/) summarizes this span.

### 5.2 Shader-based zoom detail

**DECIDED direction.** Render the ring as an annular surface with a dedicated procedural shader. Preserve one seeded global ring structure while increasing visual detail with zoom:

1. **Distant system view:** show a smooth annulus with readable radial bands, divisions and gaps, driven by a radial density/optical-depth profile.
2. **Intermediate view:** reveal filtered grain, clumps and density variation without aliasing.
3. **Close view:** use a stable procedural field of particle-like dots/chunks in ring-local coordinates. Increase their apparent size and shape detail as the camera approaches, so individual-looking icy or rocky pieces resolve at a substantially greater camera distance than the dedicated minor-moon close-up.

The shader should sample the same global ring profile at every zoom level. A suitable domain is ring-plane radius and azimuth on an annular mesh, with a seeded cell/hash or blue-noise-like distribution for particle centers and sizes. Shade the flecks with varied material color, roughness and simple facet/normal cues so they read as reflective chunks rather than a flat stipple texture. Use screen-space derivatives or equivalent filtering to stabilize and antialias the field as it moves and changes scale.

Animate the pattern with differential orbital motion: angular flow depends on radius, rather than rotating the entire ring texture at one rate. Derive and wrap phases from sandbox time and host mass so the same ring state is reproducible and adjacent radial bands shear coherently. A few density waves, streaks and clumps can make the distribution less uniform. Keep the procedural sample world-anchored so it does not crawl or reshuffle as the camera moves.

These are shader-rendered visual particle samples, not individually addressable or authoritative rocks. Do not create billions of ECS entities, run particle N-body simulation or allocate a complete ring-sized particle buffer. Per-frame work should be bounded by the annulus' visible screen coverage and a fixed shader evaluation cost.

### 5.3 Depth and lighting cues

**PROVISIONAL visual techniques.** Use the thin ring geometry, opacity structure and lighting to give the shader field depth without turning the rings into a thick halo:

- Vary optical depth with radius. Dense bands should partially obscure the planet or far-side ring through them; gaps and sparse ringlets should reveal what lies behind. Let viewing angle affect effective path opacity.
- Light particles from the system star with a ring-material response that varies by composition, roughness, illumination angle and view angle. A restrained phase-angle response can suggest stronger backscatter or an opposition brightening without a full radiative-transfer model.
- Compute the host planet's shadow across the ring plane and the ring's shadow on the host. Their changing positions make the ring plane legible in depth. Moon shadows can be added if they remain affordable and visually useful.
- Add subtle ringshine: sunlight reflected from the lit ring surface can provide a weak fill on the host's night side and nearby bodies. Keep this secondary to direct illumination and make it profile-driven so the effect can be tuned per ring system.
- Use layered particle-like forms, small normal/height variations and local self-shadow cues for close views. Keep their aggregate vertical thickness near the intended thin-disk appearance; stronger local relief is a presentation approximation and should be inspectable/tunable.
- Preserve perspective and occlusion where the ring passes in front of and behind the planet. Test above-plane, low-elevation/edge-on and backlit views so transparency and depth ordering do not flatten the ring into a decal.

NASA Cassini images document both ring shadows on Saturn and shadows cast by moons and out-of-plane structures across the rings. Sunlit rings can also illuminate the planet's night side. Ring brightness varies with viewing phase; Cassini photometry identifies an opposition surge near zero phase angle. These observations motivate the cues above, but do not require a complete particle-scattering simulation. Use analytic opacity/shadow masks or similarly bounded approximations before considering full shadow-map or radiative-transfer work. See [NASA on ring shadows](https://science.nasa.gov/photojournal/rings-and-shadows/), [NASA on shadows across the rings](https://science.nasa.gov/resource/shadows-everywhere/), [NASA on ringshine](https://science.nasa.gov/photojournal/light-and-dark-tricks/), and [Cassini observations of Saturn's ring opposition effect](https://www.sciencedirect.com/science/article/pii/S0019103513003849).

Use screen-space LOD selection and smooth cross-fades or filtered shader transitions to avoid popping. The display-space mapping is a significant implementation risk: ring radii, orbiting moons and the parent body must remain visually registered in all scale modes. Rings are thin physically, but presentation may emphasize their visibility as part of the parent system; preserve the intended cross-scale shape rather than applying a separate arbitrary ring scale.

### 5.4 Moon overlap and wake investigation

**DECIDED first-pass visual allowance.** Major moons may overlap or appear embedded in rings. Do not require moon-cleared gaps, gravitational scattering, capture or detailed ring exchange for the first ring pass. Evaluate the overlap visually and adjust the interaction model later.

**INVESTIGATE before committing to a wake feature.** Study whether moons travelling through or embedded in a ring should produce a visible wake. Pan is an example of a small moon within Saturn's Encke Gap that creates waves and wakes in nearby ring material; [NASA's Pan overview](https://science.nasa.gov/saturn/moons/pan/) describes these interactions. The proposed investigation should establish:

- Which moon sizes/orbits produce a legible wake at the game's available zoom levels.
- Whether a seeded density perturbation tied to the moon's analytic orbital position and local orbital velocity can convey the effect.
- How to keep the wake stable and continuous as a moon moves, crosses a view boundary or changes ring LOD.
- Whether to represent a broad gap, trailing/leading wave, local particle displacement or a combination.
- The visual and GPU cost of the effect, and whether it is valuable enough for the first ring implementation.

This is an investigation item, not a commitment to implement a physically detailed wake. A future visual prototype can decide whether major moons, minor shepherd-like moons, or both should influence the ring profile.

Minor moons inside rings should only be visible at zoom levels where their geometry and nearby ring grains can be presented together convincingly. No separate ring-particle entities are needed around each minor moon; the local particle field is sampled from the host ring representation.

## 6. Inspection and shared controls

Expose generated feature data through the existing typed action/query contract and development-only `game.*` interface, not through an internal-only ECS view. Extend `game.inspect` to report the information needed to understand each generated result, including:

- Host satellite budget and sampled budget fraction, with generated/unused mass where applicable.
- Satellite class (major or minor), parent ID, physical mass/radius and analytical orbit.
- Host spin/equatorial orientation used for regular moon orbits and rings.
- Minor-body shape seed/profile and generator version; current close-up orientation when relevant.
- Ring seed/profile, radial bounds and profile parameters; current ring LOD or comparable presentation state if useful for visual debugging.

Generation controls should enter through the shared configuration and regeneration action. Any later player-facing manipulation or inspection action must use the same validated typed contract as ordinary controls. Preserve stable domain IDs; do not expose generic ECS mutation.

## 7. Proposed implementation order and review gates

These are proposed work boundaries for a later owner-authorized implementation task, not authorization to start them.

### Step A — Major-moon budgets and equatorial orbits

- Replace the system-wide count and round-robin allocator with per-host budget-driven sampling.
- Introduce bounded per-moon masses, convert mass to radius through composition/density, and stop when budget or stable capacity is exhausted.
- Align regular moon orbit planes with the host spin/equatorial plane.
- Update generator version, configuration validation, stable random streams, `game.inspect` and documentation.
- Review deterministic seed fixtures and a batch of generated count/mass/radius outcomes.

**Review gate:** High chance of at least one moon, multiple moons common, strong count tail-off beyond four, rare seven/eight outcomes, no typical multi-Titan system, valid stable orbits and reproducible host mass correlation.

### Step B — Minor-body records and close-up

- Add a host-agnostic minor-body record/class with bounded physical properties and compact shape seed/version.
- Implement deterministic ovaloid/freeform shape generation and cached close-up mesh LODs.
- Add focus/zoom behavior for whole-body close-ups, with a clear zoom-out return to system view.
- Preserve a physical local view of the host, visible sibling satellites and distant star sources; use camera-relative transforms/culling and a correctly projected star proxy if full star rendering is impractical.
- Extend inspection and exercise minor bodies around more than one supported host type when available.

**Review gate:** Same seed/version reconstructs the same silhouette; overview exaggeration keeps minor bodies legible while clearly smaller than major moons and hosts; a close-up frames a Pan-sized body at about 40 km field of view and restores physical scale for the host, nearby satellites and star source; zooming out returns to the ordinary system view without requiring unimplemented intermediate-scale detail.

### Step C — Ring profiles and zoom LOD

- Generate seeded ring profiles aligned with host spin and scale them with the parent in system display modes.
- Implement an annular shader with smooth distant bands, filtered intermediate grain and close procedural particle-like chunks.
- Evaluate lighting, optical depth, host/ring shadows, front/behind occlusion and shader stability from several viewing and illumination angles.
- Allow the agreed major-moon overlap and inspect it visually before adding orbit-dependent gaps.
- Include at least one ringed gas-giant fixture and inspect all scale modes.

**Review gate:** Ring bands remain registered to their host and satellites across scale modes; the particle pattern remains stable as the camera and sandbox time advance; dots read as lit chunks with visible depth and opacity, not a flat screen-space texture; LOD transitions preserve the same global pattern without obvious popping; work remains bounded as ring extent grows.

### Step D — Wake feasibility study

- Capture candidate moon/ring configurations and assess wake readability, stability, and GPU cost.
- Decide whether to proceed with a stylized analytic wake, limit it to certain moon classes, defer it, or omit it.
- If approved later, expose all generated wake inputs and current presentation state through inspection.

## 8. Verification and performance evidence

When implementation is authorized, verify:

- Repeated generation with the same seed, settings and generator version reproduces budgets, satellite classes, physical values, orbit elements, shape descriptions and ring profiles.
- Host mass budgets are respected; satellite masses remain positive and finite; generated stable orbital intervals do not overlap invalidly.
- Batch statistics match the intended population tendencies, including the low-moon tail, common multiples and rare high-count systems.
- Equatorial moon/ring orientation agrees with the host spin pole, including tilted hosts.
- Minor-body shapes are bounded, reconstructible and sufficiently tessellated at close-up without per-frame regeneration.
- Ring shader work is bounded by visible screen coverage; all LODs represent one seeded radial profile and do not crawl during camera or time changes.
- The overlap fixture, zoom transitions and close-up return path are visually reviewed in the actual renderer.
- `game.inspect` and the normal generation/navigation controls expose the same supported state and behavior.

Record release-mode generation and rendering measurements on representative hardware, including a deliberately dense system. More analytical bodies are expected to cost less than dynamic local simulation, but every new body still adds generation, presentation and inspection work. Do not infer performance from analytic orbits alone.

## 9. References

- [Regular satellite-system mass ratios and formation models, MNRAS (2019)](https://academic.oup.com/mnras/article/488/1/1005/5528632)
- [Pan — NASA Science](https://science.nasa.gov/saturn/moons/pan/)
- [Cassini science: Saturn's rings — NASA Science](https://science.nasa.gov/mission/cassini/science/rings/)
- [Rings and Shadows — NASA Photojournal](https://science.nasa.gov/photojournal/rings-and-shadows/)
- [Shadows Everywhere — NASA Science](https://science.nasa.gov/resource/shadows-everywhere/)
- [Light and Dark Tricks — NASA Photojournal](https://science.nasa.gov/photojournal/light-and-dark-tricks/)
- [The opposition effect in Saturn's main rings as seen by Cassini ISS](https://www.sciencedirect.com/science/article/pii/S0019103513003849)
- [World generation](design/world-generation.md)
- [Rendering and navigation](design/rendering-and-navigation.md)
- [Technical architecture](design/technical-architecture.md)
- [Scene command and scenario API](command-control.md)
