# Satellite systems and minor bodies

**Status** — Mixed current baseline and design proposal. Minor-body generation and deterministic shapes are implemented; procedural shape and texture quality are owner-accepted. Continuous zoom and ordinary system visibility are implemented. The population law is a provisional Solar-System-informed prior, and the owner reports the 164-body default system feels smooth; measured performance remains outstanding. The proposed per-host major-moon mass budget remains a separate design direction. Accepted ring rendering and 2D minor-moon wakes are summarized in [Ring systems](ring-systems.md).

**Purpose** — Define a direction for generating major moons and adding small irregular satellites. Keep generated world data deterministic and inspectable, and keep runtime orbital motion analytic.

This guide complements [Ring systems](ring-systems.md), [world generation](../design/world-generation.md), [rendering and navigation](../design/rendering-and-navigation.md), [technical architecture](../design/technical-architecture.md), and the [typed command and inspection contract](../command-control.md). Those documents remain authoritative for their accepted scopes and project-wide invariants.

## 1. Goals and boundaries

The features should make giant-planet systems feel populated and varied, and make very small irregular moons worth inspecting at close range.

**DECIDED.**

- Major-moon abundance is determined per host planet from a physical satellite-mass budget. Remove the current system-wide moon-count target and round-robin allocation.
- Major moons should usually be present, most gas giants should produce a few, and higher counts should become progressively rarer. Seven or eight should remain possible, exceptional outcomes. A typical giant should not accumulate many Titan-scale moons.
- Regular major-moon orbits should follow the host's equatorial plane, defined by its spin pole, with independently seeded, zero-mean Gaussian tilt components in the local tangent plane. Use a 2.5° standard deviation per component, so 5° is a two-standard-deviation component offset; the total tilt has a Rayleigh distribution and no hard cutoff. Distant or captured exceptions are outside the first regular-moon model.
- Minor-body generation is conceptually independent of gas giants and should be reusable for small bodies around rocky planets later.
- Minor bodies are inspected in a system-view close-up. They do not have a landable or tiled surface.
- No runtime N-body simulation is planned.
- Major-moon atmospheres are deferred until the solid-world atmosphere work. They are not required for this feature.

This plane choice follows the regular satellite systems we can compare: Saturn's rings and larger moons orbit close to the planet's equator, with Mimas and Tethys about 1–1.5° from the ring plane; the Galilean moons' inclinations to Jupiter's equator are about 0.04–0.51°. These are useful priors, not a universal rule for distant or captured satellites. The prior generator copied the planet's orbit plane around its star, which caused generated moons to visibly tilt away from the host's spin-aligned ring. The current generator instead samples independent zero-mean Gaussian angular offsets in the host-equatorial tangent plane, with σ = 2.5° per axis.

**PROVISIONAL.** Use generation-time calculations, compact versioned records and deterministic runtime evaluation. Prefer a visually legible result when a scientific approximation conflicts with the desired presentation.

## 2. Current implementation baseline

The major-moon generator still samples a system-wide moon count from a uniform range, calculates stable moon-orbit annuli for eligible planets, then distributes the requested count among them. It has caps of four moons per planet and sixteen per system. Generated major-moon radii currently come from broad profile ranges, approximately 0.08–0.5 Earth radii. Their orbit planes are aligned to the host spin/equatorial plane with seeded Gaussian tangent-plane variation (σ = 2.5° per axis; 5° at two standard deviations).

Minor bodies have an independent, seeded generation pass and stable `minor-moon` IDs. The provisional generator uses a host-conditioned Poisson count with separate rocky, unringed-giant and ringed-giant rates, mildly scaled by host mass and bounded to 0–200, with means of 100 for unringed and 140 for ringed Jupiter-mass gas giants. Radius follows a bounded differential size law; composition is sampled from host type, distance relative to an approximate ice line and orbit class, then bulk density and radius determine physical mass. Regular moons use low-e, near-equatorial prograde orbits; an irregular branch samples broad inclinations and eccentricities with a retrograde bias. Where a ringed host has a stable overlap between its ring annulus and regular-moon orbit bounds, generation places at least two coplanar ring-plane moonlets at distinct interior radii when the count cap allows; their eccentricities are limited so their entire radial orbits remain within the overlap. The existing seeded 70% chance adds a third moonlet near the outer part of the annulus, with a small configurable inclination spread. Ring-plane and some regular bodies are generated synchronously. The default startup no longer injects reserved wake specimens. These counts and distributions are tuning priors, not a measured census of satellite populations.

Generated material is inspectable and constrains the sampled density, but it does not select a distinct visual surface palette yet; minor-moon texture and color are generated from the shape/body seed. The current population samples host-stable annuli and individual eccentricities/inclinations but does not model mutual satellite perturbations, collisions or long-term orbital evolution. High-count systems are therefore analytical visual populations, not integrated stable satellite configurations.

Relevant implementation areas include:

- `src/universe/generation/moons.rs` — major-moon count and allocation.
- `src/universe/generation/minor_moons.rs`, `minor_moon_population.rs`, `minor_moon_orbits.rs` and `minor_moon_properties.rs` — minor-body population and seeded physical/orbital traits.
- `src/universe/generation/orbit_layout.rs` — major-moon Roche, Hill-sphere and orbit-spacing bounds.
- `src/universe/model/generation/config.rs` and `profiles.rs` — system and minor-moon generation settings.
- `src/universe/model/celestial.rs` and `src/universe/model/minor_moon.rs` — body records and compact minor-moon attributes/shape descriptor.
- `src/presentation/display_scale.rs`, `src/presentation/scene/position_update.rs`, `proxy_update.rs`, `navigation.rs`, `setup.rs` and `geometry/minor_body_*` — display mapping, continuous focus behavior, proxies, deterministic meshes and cache.
- `src/presentation/remote/inspection.rs` — read-only `game.inspect` body and presentation data.

The system evaluates hierarchical Keplerian orbits analytically and records spin poles in system coordinates. Minor-body zoom is part of ordinary navigation: presentation scale and orbital context adapt continuously, with a body-relative precision frame at close range. Other system bodies, orbit paths and rings remain available. Generated traits are versioned and sampled from stable body paths and generation stages, so unrelated generation changes do not perturb existing traits.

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
6. Assign orbital slots among the stable annulus with adequate spacing. Align regular moon orbital planes with the host equator and sample their two tangent-plane tilt components independently from zero-mean Gaussians with σ = 2.5°. Distant or captured exceptions are outside the first regular-moon model.
7. Validate that generated masses do not exceed the sampled budget, radii and orbits are finite, and the set of orbits fits the stable annulus.

The candidate-mass distribution is a major tuning control. It should permit a few large moons, several smaller major moons, and rare high-count systems without routinely filling one host with many Titan-sized bodies. Existing moon-radius profile ranges should be reconsidered as part of this work; simply increasing the old cap while retaining the old size sampler would not meet the budget goal.

The major-moon budget describes the regular satellite population. Minor moons have their own population settings and should not spend a meaningful share of the major-moon budget.

### 3.3 Dense-ring exclusion

**DECIDED.** Major moons stay well clear of the entire ring system. When a host has a generated ring profile, place every major moon outside the profile's outer edge; authored gaps are not orbital slots. At maximum configured moon eccentricity, periapsis must remain three approximate satellite Hill radii beyond that edge. Estimate the Hill radius using the maximum configured moon mass, producing a conservative bound before individual moons are sampled. Keep the orbit inside the host's stable Hill boundary. If those constraints leave no stable interval, do not allocate a major moon to that host; other hosts may still receive it. A nonempty stable interval can hold one moon even when it is too narrow for a multiple-moon system; orbital spacing limits apply between siblings. This separation keeps future moon atmospheres and surface landings independent of ring passage. Minor moons may occupy or cross rings and receive the accepted 2D wake effect; dynamic moon-created gaps and physical moon/ring exchange remain out of scope.

The current ring feature models dense main annuli only. Diffuse dust clouds, including E-ring/gossamer-ring analogues and moons embedded within them, are outside the game's planned ring model.

### 3.4 Desired population outcomes

**DECIDED target behavior; numeric frequencies remain OPEN.**

- A gas giant has a high chance of at least one major moon and a small chance of none.
- Multiple major moons are common.
- Most hosts should fall in the low single digits; frequency should decline sharply beyond four.
- Five-moon systems occur occasionally; seven- or eight-moon systems are possible but rare.
- More massive gas giants should show a tendency toward more major moons through their larger budget.
- A high-mass host can still produce few large moons, while a lower-mass host can produce several smaller ones.

Evaluate these outcomes across a reproducible batch of generated systems. Tune a mass-budget distribution and moon mass spectrum rather than imposing a fixed count table.

### 3.5 Configuration, caps and compatibility

**DECIDED.** Abolish the user-facing system-wide moon-count range. Replace it with explicit per-host budget and mass-spectrum controls, with profile defaults and validated overrides where useful. Do not retain a low global count quota that suppresses the requested population.

Keep bounded generation and memory safeguards. A derived maximum based on supported planets and per-host limits is acceptable as a safety bound, but it should not act as the population distribution. Revisit `MAX_MOONS_PER_PLANET`, `MAX_MOONS_PER_SYSTEM`, configuration validation and capacity planning together. A selected mass budget must not fail generation just because its desired count exceeds available stable orbits; generate only what fits and report unused budget in inspectable output.

Changing the generator's sampling rules changes seeded results. Update the generator version and keep new random stages keyed independently by stable host/body identity and stage. Include the sampled budget, budget fraction, generated moon masses, and any unused remainder in read-only inspection so results can be evaluated.

## 4. Minor moons: deterministic freeform bodies

### 4.1 Body class and generation

**DECIDED.** Minor moons are a new body class, not a presentation-scale label for existing major moons. They should generally be small, ovaloid objects with broad, distinctive deformations enabled by their weak self-gravity. Pan is one possible outcome, not the general template. Its approximately 27 km diameter and prominent equatorial ridge are useful scale and morphology references. [NASA describes Pan's size, orbit and ridge](https://science.nasa.gov/saturn/moons/pan/).

**PROVISIONAL.** Build a shape family that can produce different silhouettes: elongated or flattened bodies, asymmetry, broad lobes, angular or indented regions, and, for some bodies, an accreted equatorial ridge. Shape variation should be structured at the body scale; fine random noise alone will not make a convincing irregular moon.

The body should have stable identity, parent, physical size/mass/composition, analytical orbit, and a compact shape description. Minor-body rules should be host-agnostic so they can later apply to rocky planets as well as gas giants. They must not imply that all generated small bodies are landable worlds.

**IMPLEMENTED PROVISIONAL GENERATION BASELINE.** Counts follow a truncated Poisson law over configured 0–200 support. Base means are 0.7 for rocky hosts, 100 for unringed gas giants and 140 for ringed gas giants, scaled by host mass to exponent 0.12. At Jupiter mass, expected counts are about 100 and 140 respectively. Ringed hosts with stable overlap and a count cap of at least two receive a floor of two coplanar ring-plane moonlets at separate radii inside the dense annulus; a seeded 70% chance adds a third near the outer part with a 0.35° host-equator Rayleigh tilt. Those orbits are capped to stay fully within the annulus. Radius support is 3–30 km with differential dN/dR ∝ R^-2.8; bulk density is drawn from the selected material family intersected with 300–10,000 kg/m³. Low-e regular bodies use 0–0.04 eccentricity and host-equator Rayleigh tilt σ=2.5°. The 15% irregular branch uses e=0.10–0.55 and 35–60° prograde or 120–170° retrograde host-relative tilts, with a 70% retrograde bias. Spin poles follow the orbital normal for regular bodies and are isotropic for irregulars. Synchronous spin is sampled with probability 0.45 for regular and 0.95 for ring-plane bodies; locked spin uses the orbital mean motion and a host-facing epoch phase. Free-spin periods are floored at an approximate rubble-pile breakup period.

Regular and ring-plane minor-body semimajor axes are seeded and log-spaced between the Roche/surface clearance and 0.3 of the host Hill radius. The two baseline ring-plane slots are moved to distinct positions inside the stable overlap with the generated dense annulus; an optional third slot is biased toward its outer part. Their eccentricity is capped against both annulus edges so the orbit remains inside the ring for its full cycle. Irregular satellites remain within 0.4 Hill for prograde orbits and 0.55 Hill for retrograde orbits, with apocenter bounds applied after eccentricity is sampled. Other minor moons may cross ring material, and major-moon ring exclusion does not apply. The previous four reserved ring-wake IDs and their forced generation paths have been removed; the optional debug startup now focuses a generated ring-plane moon when available.

### 4.2 Compact shape data and rendering

**DECIDED.** Store enough seed/versioned data to reconstruct the same shape when the moon is revisited. Do not persist a large unique mesh for every generated minor moon as the authoritative representation.

**PROVISIONAL.** The compact descriptor stores a deterministic shape seed and shape-generator version. The current generator derives its morphology family and low-dimensional shape parameters deterministically from that seed, so a separate family field is not required for reconstruction. Add explicit fields only if future tools need to author or inspect those parameters independently of the seed. Meshes are generated during presentation setup and cached in a bounded 256-descriptor cache. The default 164-body seed fits; when a system exceeds the cap, remaining bodies use the shared sphere proxy and do not receive a cached interaction envelope. This cap is a memory/work bound, not an eviction or visit-time rebuild policy. Use appropriate mesh LODs at close range. The body record's radius is used as the nominal physical size and its mass is calculated from a sphere of that radius. The sampled triaxial axis factors are normalized to preserve volume, while broad morphology and surface deformations are not explicitly volume-normalized; the resulting density is therefore an approximate bulk density for the rendered shape.

The generation seed determines the shape, independent of visit order. **Implemented:** body orientation is analytic and stable, derived from the body's spin pole, signed spin rate, phase at simulation epoch, and sandbox time. It does not change on close-up visits and does not alter the analytical orbit. This is preferred to assigning a random orientation on each visit.

**PROVISIONAL — authoritative record and persistence boundary.** Keep physical body state and shape reconstruction data in the authoritative generated-system records; keep meshes, materials, Bevy entities, and close-up caches transient. A minor-body record needs a stable ID and parent ID, body class/composition, mass, volume-equivalent radius, analytical orbit and spin, plus a compact shape descriptor. The initial descriptor stores a shape-generator version and deterministic seed. Add a family identifier and sampled low-dimensional parameters if the eventual shape generator cannot reconstruct the same silhouette from those fields. Preserve old generator versions or provide migrations; never make a generated mesh the saved source of truth.

For durable generated systems, use a versioned snapshot around the canonical system data: schema version, system ID, generation seed/version, canonical and resolved settings, orbital frames, and body records including overrides and compact minor-body descriptors. The code provides a JSON schema-v2 codec around `GeneratedSystem`; decoding validates its records and orbital relationships. Loading a snapshot restores those records rather than regenerating the system from its seed; presentation meshes and caches are rebuilt when presentation is built, subject to the 256-descriptor cache bound described above. This is a data-model serialization boundary only. It is not an implemented savegame feature, is not connected to application file management or a load flow, and does not include player progress or camera state. No savegame work is required to complete the minor-moon feature. Minor-body count law remains provisional and may change; generated bodies themselves are represented in the snapshot's body list.

### 4.3 Close-up navigation

**DECIDED.**

- Minor bodies remain in the system-view interaction domain: there is no landing, surface tiling or surface exploration.
- In ordinary adaptive and exaggerated system views, minor bodies may be visually inflated to make them selectable and readable. Preserve a clear qualitative size difference between minor bodies, major moons and their host; exact overview scale is not required.
- Zooming toward a minor body remains part of ordinary system navigation. Do not require a separate close-up render mode or a focus action to enter physical scale. Transition the selected body's presentation scale and orbital context continuously as camera zoom changes.
- At close range, render the minor body at physical scale. If the view spans roughly 30–40 km, surrounding visible bodies must have their physical sizes and positions relative to that field of view. A Pan-sized body should be comfortably viewable at about this scale.
- Keep other bodies available through the zoom transition. Evaluate sibling major and minor moons at the current sandbox time and show those that are physically nearby and visible. Do not hide all unrelated system bodies solely because a minor moon is selected; apply ordinary visibility/culling based on the camera view.
- Keep the system's star or stars at physically derived scale and placement when visible. Use the actual star representation if precision and performance allow; otherwise use a distant point/disc/light placeholder.
- Orbital position remains tied to the host through the analytical orbit and simulation time. A body can be followed while it moves without an N-body solve.

Use camera-relative or body-relative coordinates for kilometer-scale precision. A floating local origin may follow the camera or selected body, but crossing into that frame must not change the navigation mode, hide the surrounding system, or cause a visible position/scale jump. Subtract high-precision physical positions before conversion to `f32`; keep authoritative absolute positions unchanged. Preserve body identity and analytic spin/orbits throughout the zoom.

Presentation scale therefore changes continuously from a legible overview hierarchy toward physically coherent close-range sizes and positions.

### 4.4 Population controls

**PROVISIONAL BASELINE.** Count, size, composition/density, eccentricity, inclination, ring-plane probability and spin controls are inspectable through game.describe and game.inspect. Gas-giant count means now target about 100 minor moons for unringed and 140 for ringed Jupiter-mass hosts, with a 0–200 per-host support cap. The owner reports the open 164-minor-moon release instance feels smooth; generation/replacement timing and frame-time profiling remain unmeasured.

## 5. Inspection and shared controls

Expose generated feature data through the existing typed action/query contract and development-only `game.*` interface, not through an internal-only ECS view. Extend `game.inspect` to report the information needed to understand each generated result, including:

- Host satellite budget and sampled budget fraction, with generated/unused mass where applicable.
- Satellite class (major or minor), parent ID, physical mass/radius and analytical orbit.
- Host spin/equatorial orientation used for regular moon orbits.
- Minor-body shape seed/profile and generator version; current close-up orientation when relevant.
- Minor-body generation settings and each body's composition, derived bulk density, mass, radius, orbit class, analytical orbit parameters and spin.

Generation controls should enter through the shared configuration and regeneration action. Any later player-facing manipulation or inspection action must use the same validated typed contract as ordinary controls. Preserve stable domain IDs; do not expose generic ECS mutation.

## 6. Proposed implementation order and review gates

These are proposed work boundaries for a later owner-authorized implementation task, not authorization to start them. By owner direction, begin the minor-body track before the independent major-moon budget redesign in Step A; the existing major-moon count behavior remains unchanged meanwhile.

### Step A — Major-moon budgets and equatorial orbits

- Replace the system-wide count and round-robin allocator with per-host budget-driven sampling.
- Introduce bounded per-moon masses, convert mass to radius through composition/density, and stop when budget or stable capacity is exhausted.
- Align regular moon orbit planes with the host spin/equatorial plane, using independent zero-mean Gaussian tangent-plane offsets with σ = 2.5° per axis (5° at 2 SD).
- Keep every major moon outside the full ring annulus, including authored gaps, with conservative clearance over the complete eccentric orbit.
- Update generator version, configuration validation, stable random streams, `game.inspect` and documentation.
- Review deterministic seed fixtures and a batch of generated count/mass/radius outcomes.

**Review gate:** High chance of at least one moon, multiple moons common, strong count tail-off beyond four, rare seven/eight outcomes, no typical multi-Titan system, valid stable orbits and reproducible host mass correlation. Regular moon orbital poles follow the host spin pole with the specified zero-mean Gaussian tilt distribution, and major moons remain outside the complete ring annulus.

### Step B — Minor-body records and close-up

- **Implemented:** The `MinorMoon` body class and stable `minor-moon` IDs, compact serializable shape and physical/orbit-class descriptors, deterministic population/material/orbit/spin/shape stages, and schema-v2 generated-system snapshots. Startup uses ordinary generated moons without reserved fixture IDs.
- **Implemented:** Seeded irregular icosphere meshes generated from each shape descriptor, four cached LOD levels with a fixed 256-shape cache cap, and a close-up LOD ceiling of 5,120 triangles per body. The mesh levels are generated when a minor-body presentation is populated and reused for that descriptor. The cap covers the current 164-body default and one full 200-body host; systems above the cap fall back to a shared sphere for uncached bodies. Camera advancement precedes proxy LOD selection so detail follows the current frame's camera pose; the latest ordering change still needs visual confirmation.
- **Implemented and owner-reviewed:** Minor-body focus uses an earlier camera-distance Adaptive curve (fully physical at 0.0001 display units, fully Adaptive at 32) to transition the wider system before the entire system fills the view. Ring-host minor moons stay proportional to the host's currently displayed radius, so their locations remain fixed against host rings while interplanetary distances compress. Minor focus does not add context-spacing expansion between planets. At full focus, a body-relative precision frame subtracts the selected body's physical `DVec3` position before conversion to `f32`; it does not hide other bodies, orbit paths, or rings. Zooming out follows the same scale curve, while `ReturnToOverview` explicitly returns to the saved camera pose and scale mode. Procedural shapes and textures are accepted as visually complete, including repeated random appearance regeneration.
- **Implemented:** `game.inspect` reports the descriptor, physical values, orbit, mesh-cache state and active local-frame origin/context IDs. `game.describe` documents the presentation contract and cache limits.
- **Implemented:** Pressing `J` while a minor body is fully focused regenerates its seeded mesh and rocky surface palette live, leaving its physical and orbital state intact. The equivalent `regenerate_minor_body_appearance` typed action is available through the development HTTP interface; inspection exposes the new descriptor and appearance seed.
- **Accepted:** Procedural shape and texture quality has passed owner review (2026-12-20), including repeated random appearance regeneration.
- **Not minor-moon feature work:** The generated-system JSON codec is not connected to an application save/load flow. It does not imply that a savegame system exists or is needed for minor moons.
- **Population stress pass:** The owner requested defaults targeting roughly 50–200 minor moons per large gas giant. Defaults now use expected counts of 100 for unringed and 140 for ringed Jupiter-mass giants, with a per-host support cap of 200. The owner reports the default 164-body release instance feels smooth. Generation/replacement timing, frame time, memory use and larger multi-giant systems remain unmeasured.

**Review state:** Deterministic reconstruction, accepted procedural shape quality, overview size hierarchy, stable spin, continuous zoom, relative ring-host positioning and visibility of the surrounding system are implemented. The requested high population is in the default configuration and has qualitative owner approval. Quantified release performance at representative hardware and at the upper population range remains open. Generated body names from weighted offline lists are separately specified in [world generation](../design/world-generation.md) but are not implemented; that cross-cutting naming feature is outside the minor-moon chapter's accepted scope.

## 7. Verification and performance evidence

When implementation is authorized, verify:

- Repeated generation with the same seed, settings and generator version reproduces budgets, satellite classes, physical values, orbit elements and shape descriptions.
- Host mass budgets are respected; satellite masses remain positive and finite; generated stable orbital intervals do not overlap invalidly.
- Batch statistics match the intended population tendencies, including the low-moon tail, common multiples and rare high-count systems.
- Equatorial moon orientation agrees with the host spin pole, including tilted hosts.
- Minor-body shapes are bounded, reconstructible and sufficiently tessellated at close-up without per-frame regeneration.
- Minor-body zoom transitions and the close-up return path are visually reviewed in the actual renderer.
- `game.inspect` and the normal generation/navigation controls expose the same supported state and behavior.

Record release-mode generation and rendering measurements on representative hardware, including a deliberately dense system. More analytical bodies are expected to cost less than dynamic local simulation, but every new body still adds generation, presentation and inspection work. Do not infer performance from analytic orbits alone.

## 8. References

- [Regular satellite-system mass ratios and formation models, MNRAS (2019)](https://academic.oup.com/mnras/article/488/1/1005/5528632)
- [Saturn's rings and larger moons near the equatorial plane — NASA](https://science.nasa.gov/resource/circling-saturn/)
- [Galilean satellite inclinations to Jupiter's equator — NASA NTRS](https://ntrs.nasa.gov/api/citations/19960034329/downloads/19960034329.pdf#page=41)
- [Pan — NASA Science](https://science.nasa.gov/saturn/moons/pan/)
- [World generation](../design/world-generation.md)
- [Rendering and navigation](../design/rendering-and-navigation.md)
- [Technical architecture](../design/technical-architecture.md)
- [Scene command and scenario API](../command-control.md)
