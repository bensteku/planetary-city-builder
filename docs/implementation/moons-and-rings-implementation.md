# Satellite systems and minor bodies

**Status — Minor-moon presentation follow-up active; major-moon generation implemented (2026-12-20).** The owner accepted minor-moon shape generation and approved material-aware surface colors. Minor moons now use seeded material palettes, finer procedural texture and simple crater features; this appearance update is ready for owner visual review. A smooth wake fade through the physical-to-presentation scale handoff is implemented and awaits visual review. The owner reports the 164-body default system feels smooth and confirmed the ring-embedded population bias looks good. Major-moon generation uses per-host mass budgets for rocky planets and gas giants, with material-conditioned sizes, stable orbital packing and inspectable budget outcomes; its owner visual review remains outstanding. Quantified release generation and frame-time performance remain unmeasured. Ring behavior is summarized in [Ring systems](ring-systems.md).

**Purpose** — Record the implemented major-moon generation and accepted minor-moon feature. Keep generated world data deterministic and inspectable, and keep runtime orbital motion analytic.

This guide complements [Ring systems](ring-systems.md), [world generation](../design/world-generation.md), [rendering and navigation](../design/rendering-and-navigation.md), [technical architecture](../design/technical-architecture.md), and the [typed command and inspection contract](../command-control.md). Those documents remain authoritative for their accepted scopes and project-wide invariants.

## 1. Goals and boundaries

The features should make giant-planet systems feel populated and varied, and make very small irregular moons worth inspecting at close range.

**DECIDED.**

- Major-moon abundance is determined per host planet from a physical satellite-mass budget; the former system-wide moon-count target and round-robin allocation are removed.
- Major moons should usually be present, most gas giants should produce a few, and higher counts should become progressively rarer. Seven or eight should remain possible, exceptional outcomes. A typical giant should not accumulate many Titan-scale moons.
- Regular major-moon orbits should follow the host's equatorial plane, defined by its spin pole, with independently seeded, zero-mean Gaussian tilt components in the local tangent plane. Use a 2.5° standard deviation per component, so 5° is a two-standard-deviation component offset; the total tilt has a Rayleigh distribution and no hard cutoff. Distant or captured exceptions are outside the first regular-moon model.
- Minor-body generation is conceptually independent of gas giants and should be reusable for small bodies around rocky planets later.
- Minor bodies are inspected in a system-view close-up. They do not have a landable or tiled surface.
- No runtime N-body simulation is planned.
- Major-moon atmospheres are deferred until the solid-world atmosphere work. They are not required for this feature.

This plane choice follows the regular satellite systems we can compare: Saturn's rings and larger moons orbit close to the planet's equator, with Mimas and Tethys about 1–1.5° from the ring plane; the Galilean moons' inclinations to Jupiter's equator are about 0.04–0.51°. These are useful priors, not a universal rule for distant or captured satellites. The prior generator copied the planet's orbit plane around its star, which caused generated moons to visibly tilt away from the host's spin-aligned ring. The current generator instead samples independent zero-mean Gaussian angular offsets in the host-equatorial tangent plane, with σ = 2.5° per axis.

**PROVISIONAL.** Use generation-time calculations, compact versioned records and deterministic runtime evaluation. Prefer a visually legible result when a scientific approximation conflicts with the desired presentation.

## 2. Current implementation baseline

Major-moon generation version 16 samples an independent budget for each rocky planet and gas giant, then spends it on bounded candidate masses. A separate occurrence prior allows moonless hosts; generated body counts emerge from the budget, mass spectrum and stable orbital capacity. The per-host safety limit is eight; the system limit is derived as twelve planets times eight. Moon radius is derived from sampled mass and material-conditioned density and remains within the supported 0.08–0.5 Earth-radius range. Orbit planes remain aligned to the host spin/equatorial plane with seeded Gaussian tangent-plane variation (σ = 2.5° per axis; 5° at two standard deviations).

Minor bodies have an independent, seeded generation pass and stable `minor-moon` IDs. The provisional generator uses a host-conditioned Poisson count with separate rocky, unringed-giant and ringed-giant rates, mildly scaled by host mass and bounded to 0–200, with means of 100 for unringed and 140 for ringed Jupiter-mass gas giants. Radius follows a bounded differential size law; composition is sampled from host type, distance relative to an approximate ice line and orbit class, then bulk density and radius determine physical mass. Regular moons use low-e, near-equatorial prograde orbits; an irregular branch samples broad inclinations and eccentricities with a retrograde bias. Where a ringed host has a stable overlap between its ring annulus and regular-moon orbit bounds, generation places at least two coplanar ring-plane moonlets at distinct interior radii when the count cap allows; their eccentricities are limited so their entire radial orbits remain within the overlap. The existing seeded 70% chance adds a third moonlet near the outer part of the annulus, with a small configurable inclination spread. Ring-plane and some regular bodies are generated synchronously. Default startup uses ordinary generated moons; the optional debug startup can focus a generated ring-plane moon. These counts and distributions are tuning priors, not a measured census of satellite populations.

Generated material is inspectable and constrains the sampled density. It also selects a broad visual palette: porous ice is pale and cool, ice-rock mixtures are muted and mottled, carbonaceous bodies are dark, silicate bodies are warmer, and metal-rich bodies use dark iron-gray tones with restrained warm flecks. A small seeded brightness/tint variation keeps bodies within each family from looking identical. The existing shader adds a fine noise layer and seeded crater basins, rims and ejecta-like color accents; minor moons receive 24–32 crater features, with a handful of larger basins and many smaller impacts. This remains a low-cost procedural presentation, not a mineralogical or photo-realistic surface model. The current population samples host-stable annuli and individual eccentricities/inclinations but does not model mutual satellite perturbations, collisions or long-term orbital evolution. High-count systems are therefore analytical visual populations, not integrated stable satellite configurations.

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

**IMPLEMENTED in generation version 16.** A generation pass follows this order:

1. Select host-specific settings for each rocky planet or gas giant. Their occurrence rates, budget fractions and candidate mass ranges are separate profile priors.
2. Derive the stable annulus from the host's stellar orbit, mass and radius, the largest supported moon and the host's ring profile. Bound the complete eccentric orbit inside the stable Hill region and outside the dense-ring edge.
3. Draw a seeded occurrence result and, when present, a total budget equal to host mass times a sampled budget fraction.
4. Sample a rocky or icy material, draw density from that material's density range, sample a bounded moon mass and derive its radius. Candidate mass draws favor the large end of their logarithmic support so the budget usually produces a few substantial moons.
5. Continue until the budget cannot support another size-valid moon, the annulus capacity is reached, or the eight-body host safety limit is reached. Unspent budget is retained in the population outcome.
6. Pack orbital slots with seeded low-amplitude jitter. Check eccentric radial separation and a three-mutual-Hill-radius sibling clearance. Regular orbit planes use independent Gaussian tangent-plane tilt components with σ = 2.5°.
7. Record generated and unused mass on the host. Generation does not fail when one host has no stable annulus or cannot fit its sampled budget.

The Solar-like gas-giant prior uses a budget-fraction range of 2×10⁻⁵–4×10⁻⁴ and candidate masses of 4×10²¹–1.5×10²³ kg. The rocky-host prior uses a lower occurrence probability and a separate, wider budget-fraction range. These are tuning priors, not a measured exomoon census. A deterministic 256-system test checks that most giant hosts have moons, low single-digit outcomes are common, and counts of seven or eight stay rare.

The major-moon budget describes the regular satellite population. Minor moons have their own population settings and should not spend a meaningful share of the major-moon budget.

### 3.3 Dense-ring exclusion

**DECIDED and implemented.** Major moons stay well clear of the entire ring system. When a host has a generated ring profile, place every major moon outside the profile's outer edge; authored gaps are not orbital slots. At maximum configured moon eccentricity, periapsis must remain three approximate satellite Hill radii beyond that edge. Estimate clearance using the maximum supported moon mass before sampling individuals, then check actual sibling masses against mutual-Hill spacing. Keep all orbits inside the host's stable Hill boundary. If those constraints leave no stable interval, that host receives no major moon and reports its budget as unused; other hosts may still receive moons. Minor-moon orbital placement has no ordering constraint relative to major moons: regular and irregular minor moons can occupy outer orbits, and ring-plane moonlets can occupy the dense annulus when a stable overlap exists. Dynamic moon-created gaps and physical moon/ring exchange remain out of scope.

The current ring feature models dense main annuli only. Diffuse dust clouds, including E-ring/gossamer-ring analogues and moons embedded within them, are outside the game's planned ring model.

There is no orbital ordering rule between major and minor moons. Major moons are excluded from dense rings and stay within 0.3 of the host Hill radius. Regular minor moons also use a 0.3-Hill outer bound, while irregular minor moons can reach 0.4 Hill prograde or 0.55 Hill retrograde; ring-plane minor moonlets can sit inside the ring annulus. The separate size support currently does leave an ungenerated interval: minor moons are usually 3–30 km in radius, while major moons start at 0.08 Earth radii (about 510 km). This is a size-coverage boundary, not a rule about which moon can orbit farthest out.

### 3.4 Desired population outcomes

**DECIDED target behavior; exact population frequencies remain tunable.**

- A gas giant has a high chance of at least one major moon and a small chance of none.
- Multiple major moons are common.
- Most hosts should fall in the low single digits; frequency should decline sharply beyond four.
- Five-moon systems occur occasionally; seven- or eight-moon systems are possible but rare.
- More massive gas giants should show a tendency toward more major moons through their larger budget.
- A high-mass host can still produce few large moons, while a lower-mass host can produce several smaller ones.

Evaluate these outcomes across a reproducible batch of generated systems. Tune a mass-budget distribution and moon mass spectrum rather than imposing a fixed count table.

### 3.5 Configuration, caps and compatibility

**IMPLEMENTED.** The system-wide moon-count range is removed. `overrides.major_moons` provides validated host occurrence, budget-fraction, candidate-mass and material-density controls. Profiles supply separate rocky-planet and gas-giant defaults. Eight moons per host is a bounded safety limit, not a count law; `MAX_MOONS_PER_SYSTEM` is derived from the planet and host caps.

The generator does not fail because a selected budget exceeds orbital capacity: it generates what fits and reports unused mass. `bodies[].major_moon_population` exposes occurrence, sampled fraction, budget, generated mass, unused mass, count, stable capacity and stable-annulus bounds through `game.inspect`.

Changing the generator's sampling rules changes seeded results. Version 16 uses independently keyed host and body random stages. Generated-system snapshot schema version 3 records the new settings and host population outcomes. This codec remains separate from a savegame flow.

## 4. Minor moons: deterministic freeform bodies

### 4.1 Body class and generation

**DECIDED.** Minor moons are a new body class, not a presentation-scale label for existing major moons. They should generally be small, ovaloid objects with broad, distinctive deformations enabled by their weak self-gravity. Pan is one possible outcome, not the general template. Its approximately 27 km diameter and prominent equatorial ridge are useful scale and morphology references. [NASA describes Pan's size, orbit and ridge](https://science.nasa.gov/saturn/moons/pan/).

**PROVISIONAL.** Build a shape family that can produce different silhouettes: elongated or flattened bodies, asymmetry, broad lobes, angular or indented regions, and, for some bodies, an accreted equatorial ridge. Shape variation should be structured at the body scale; fine random noise alone will not make a convincing irregular moon.

The body has stable identity, parent, physical size/mass/composition, analytical orbit and a compact shape description. Current host-conditioned generation applies to eligible rocky planets and gas giants independently of major-moon generation. Minor bodies are not all landable worlds.

**IMPLEMENTED CURRENT BASELINE; POPULATION LAW IS A TUNING PRIOR.** Counts follow a truncated Poisson law over configured 0–200 support. Base means are 0.7 for rocky hosts, 100 for unringed gas giants and 140 for ringed gas giants, scaled by host mass to exponent 0.12. At Jupiter mass, expected counts are about 100 and 140 respectively. Ringed hosts with stable overlap and a count cap of at least two receive two coplanar ring-plane moonlets at separate radii inside the dense annulus; a seeded 70% chance adds a third near the outer part with a 0.35° host-equator Rayleigh tilt. Their radial orbits remain inside the annulus. Radius support is 3–30 km with differential dN/dR ∝ R^-2.8; bulk density is drawn from the selected material family intersected with 300–10,000 kg/m³. Low-e regular bodies use 0–0.04 eccentricity and host-equator Rayleigh tilt σ=2.5°. The 15% irregular branch uses e=0.10–0.55 and 35–60° prograde or 120–170° retrograde host-relative tilts, with a 70% retrograde bias. Spin poles follow the orbital normal for regular bodies and are isotropic for irregulars. Synchronous spin is sampled with probability 0.45 for regular and 0.95 for ring-plane bodies; locked spin uses the orbital mean motion and a host-facing epoch phase. Free-spin periods are floored at an approximate rubble-pile breakup period.

Regular and ring-plane minor-body semimajor axes are seeded and log-spaced between the Roche/surface clearance and 0.3 of the host Hill radius. The two baseline ring-plane slots are moved to distinct positions inside the stable overlap with the generated dense annulus; an optional third slot is biased toward its outer part. Their eccentricity is capped against both annulus edges so the orbit remains inside the ring for its full cycle. Irregular satellites remain within 0.4 Hill for prograde orbits and 0.55 Hill for retrograde orbits, with apocenter bounds applied after eccentricity is sampled. Other minor moons may cross ring material, and major-moon ring exclusion does not apply. `game.inspect` reports ring-plane class and orbit attributes, and the optional debug startup can focus a generated ring-plane moon.

### 4.2 Compact shape data and rendering

**DECIDED.** Store enough seed/versioned data to reconstruct the same shape when the moon is revisited. Do not persist a large unique mesh for every generated minor moon as the authoritative representation.

**PROVISIONAL.** The compact descriptor stores a deterministic shape seed and shape-generator version. The current generator derives its morphology family and low-dimensional shape parameters deterministically from that seed, so a separate family field is not required for reconstruction. Add explicit fields only if future tools need to author or inspect those parameters independently of the seed. Meshes are generated during presentation setup and cached in a bounded 256-descriptor cache. The default 164-body seed fits; when a system exceeds the cap, remaining bodies use the shared sphere proxy and do not receive a cached interaction envelope. This cap is a memory/work bound, not an eviction or visit-time rebuild policy. Use appropriate mesh LODs at close range. The body record's radius is used as the nominal physical size and its mass is calculated from a sphere of that radius. The sampled triaxial axis factors are normalized to preserve volume, while broad morphology and surface deformations are not explicitly volume-normalized; the resulting density is therefore an approximate bulk density for the rendered shape.

The generation seed determines the shape, independent of visit order. **Implemented:** body orientation is analytic and stable, derived from the body's spin pole, signed spin rate, phase at simulation epoch, and sandbox time. It does not change on close-up visits and does not alter the analytical orbit. This is preferred to assigning a random orientation on each visit.

**PROVISIONAL — authoritative record and persistence boundary.** Keep physical body state and shape reconstruction data in the authoritative generated-system records; keep meshes, materials, Bevy entities, and close-up caches transient. A minor-body record needs a stable ID and parent ID, body class/composition, mass, volume-equivalent radius, analytical orbit and spin, plus a compact shape descriptor. The initial descriptor stores a shape-generator version and deterministic seed. Add a family identifier and sampled low-dimensional parameters if the eventual shape generator cannot reconstruct the same silhouette from those fields. Preserve old generator versions or provide migrations; never make a generated mesh the saved source of truth.

For durable generated systems, use a versioned snapshot around the canonical system data: schema version, system ID, generation seed/version, canonical and resolved settings, orbital frames, and body records including overrides and compact minor-body descriptors. The code provides a JSON schema-v3 codec around `GeneratedSystem`; decoding validates its records and orbital relationships. Loading a snapshot restores those records rather than regenerating the system from its seed; presentation meshes and caches are rebuilt when presentation is built, subject to the 256-descriptor cache bound described above. This is a data-model serialization boundary only. It is not an implemented savegame feature, is not connected to application file management or a load flow, and does not include player progress or camera state. No savegame work is required to complete the moon-generation work. Minor-body count law remains provisional and may change; major-moon budget outcomes are stored with their host planet records.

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

**Accepted current controls.** Count, size, composition/density, eccentricity, inclination, ring-plane probability and spin controls are available through `game.describe`, `game.inspect` and the shared validated regeneration action. Gas-giant count means target about 100 minor moons for unringed and 140 for ringed Jupiter-mass hosts, with a 0–200 per-host support cap. The owner reports the 164-minor-moon default feels smooth; generation/replacement timing and frame-time profiling remain unmeasured. This closes the current feature scope while leaving the statistical prior tunable if later evidence or design direction warrants it.

## 5. Inspection and shared controls

Minor-moon generation settings and each body's composition, density, mass, radius, orbit class, analytical orbit, spin and compact shape descriptor are available through the typed query contract and development-only `game.*` interface. Major-moon generation settings are available through the shared regeneration action, and per-host budget outcomes are available through `game.inspect`. Stable domain IDs are preserved and generic ECS mutation is not exposed.

## 6. Scope status

**Minor-moon feature — base scope accepted; appearance update implemented.** The accepted base includes host-conditioned deterministic populations, physical and orbital traits, varied procedural bodies, stable analytic orientation, continuous zoom with ordinary system visibility, unresolved-body light cues and stateless 2D ring wakes. Ringed hosts with stable overlap receive two coplanar moonlets inside the dense annulus when the population cap allows, with an optional third. The approved material-aware palettes, added texture detail and crater features are implemented; their visual review remains open. A smooth fade through physical-scale changes is implemented and awaits visual review. Generated body naming remains part of the wider world-generation design rather than this feature.

**Major-moon feature — implementation complete, owner review pending.** Rocky planets and gas giants now use separate mass-budget priors; major moon counts emerge from sampled budgets, material-conditioned body masses and stable orbital capacity. Budget outcomes are inspectable. The default mass spectrum and profile frequencies remain tuning priors, and quantified release generation performance and long-term orbital stability remain unmeasured.

## 7. Verification and performance evidence

The owner accepted the procedural shapes and textures after repeated random regeneration, reported smooth playback in the default 164-body system, and confirmed the ring-embedded population bias looks good. The accepted ring-wake behavior was also reviewed in the renderer. No quantified release frame-time, generation-time or memory profile has been collected. The 256-descriptor cache covers the current default system and one 200-body host; additional bodies beyond the cache use the shared sphere proxy and do not receive cached interaction envelopes. Mesh vertex/index data is estimated at about 0.26 MiB per cached shape (about 67 MiB at the cap, before render-world copies); process and GPU memory were not measured.

Generation uses analytic Kepler orbits and does not model mutual satellite perturbations, collisions or long-term orbital evolution. The population and ring-embedded moonlet prior is therefore a visually tuned starting point rather than a measured exomoon census or a dynamically evolved system. A savegame flow is separate work; generated-system snapshots and transient presentation caches do not imply one is required here.

## 8. References

- [Regular satellite-system mass ratios and formation models, MNRAS (2019)](https://academic.oup.com/mnras/article/488/1/1005/5528632)
- [Saturn's rings and larger moons near the equatorial plane — NASA](https://science.nasa.gov/resource/circling-saturn/)
- [Galilean satellite inclinations to Jupiter's equator — NASA NTRS](https://ntrs.nasa.gov/api/citations/19960034329/downloads/19960034329.pdf#page=41)
- [Pan — NASA Science](https://science.nasa.gov/saturn/moons/pan/)
- [World generation](../design/world-generation.md)
- [Rendering and navigation](../design/rendering-and-navigation.md)
- [Technical architecture](../design/technical-architecture.md)
- [Scene command and scenario API](../command-control.md)
