# World generation

## 5. Universe, generation and physical plausibility

### 5.1 Global hierarchy and identity

Conceptual hierarchy: global universe state → stellar systems → celestial bodies → surface addresses / regions. The global state is the primary owner of generated systems. Each system carries a stable identity and localization in the global/interstellar game-space frame; its internal physical positions remain system-local. M2 establishes this ownership and localization model. Settlements and infrastructure are persistent geographic and economic objects, not children whose lifetime depends on the current render scene.

Use stable domain identifiers for systems, planets, moons, chunks, buildings and tracked transports. Runtime ECS entity handles are not durable save-game IDs. Maintain parent relationships for orbital evaluation and geographic anchoring. Different systems need not be loaded at high detail concurrently.

### 5.2 Procedural generation

**DECIDED.** A seed-driven, parameterizable generation sandbox is a first-class development tool, and eventually a foundation of gameplay. Generation and explicit regeneration may use computationally intensive, configurable models; their outputs become stable, versioned world data and parameters that runtime can evaluate cheaply.

**DECIDED — generation/runtime boundary (cross-cutting).** This applies to stellar systems and every planetary layer, including geology, terrain, hydrology, atmospheres, climate, rivers, mountains, cloud cover and weather. Generation may use arbitrarily sophisticated or expensive calculations—including long-running numerical simulations—when they materially improve the generated world's quality, coherence or realism. Examples include N-body calculations to derive a stable analytic orbital model, and erosion, fluid or climate models used to produce global fields and initial environmental state. The fidelity of the generation method does not require the game to repeat that method during play.

Each expensive generation process must reduce its results to deterministic, versioned runtime data: for example, orbital elements, compact physical parameters, regional summaries, sampled or hierarchical fields, deterministic seeds and initial conditions. Runtime behavior should use cheap analytical or statistical evaluation, lookups and bounded local updates over those results. Do not put a global physics, climate, erosion or fluid solve in a frame-time path. Any continuing gameplay process must have an explicit runtime representation and update budget; it need not reproduce the expensive generation process. This permits high-fidelity world creation while keeping simulation, streaming and rendering performant.

Generation still has user-facing latency, memory and reproducibility constraints. Global generation or baking may be expensive, but it must be bounded and cancellable where appropriate. On-demand chunk generation is also allowed when it samples or locally refines the established global results using bounded asynchronous work; it must not silently repeat a planet-wide solve. See [the planetary surface specification](planetary-surface.md) for terrain streaming constraints.

Generation pipeline, from coarser to finer:

1. **Astronomy:** stars, celestial composition, masses, radii, orbital elements, rotation, moon systems.
2. **Physical properties:** gravity, atmospheric potential, thermal conditions and broad geological properties.
3. **Global geography:** large-scale elevation, craters, continents, oceans, drainage, climate, biomes, resources and fertility as appropriate to body type.
4. **Local detail:** deterministically sampled elevation and materials, vegetation, rocks and similar features at requested resolutions.
5. **Runtime presentation:** lighting, rotation, orbital phase, clouds, simplified weather, seasons where useful and player modifications.

The first milestone implements only the relevant subset of astronomy and simple visual generation. Subsequent milestones introduce global geographical and environmental models. Not every property needs to be physically simulated; a coherent generated approximation is preferable to an expensive scientific model that does not improve the game.

### 5.2.1 Stellar population and classification

**DECIDED.** Classify ordinary generated stars with the two axes of the Morgan–Keenan (MK) system: spectral class and luminosity class. Spectral classes run from O, B, A, F, G, K to M, with a subtype from 0 to 9; luminosity classes I, II, III, IV and V distinguish supergiants, bright giants, giants, subgiants and dwarfs/main-sequence stars. A label such as M3 V is a cool main-sequence dwarf; M3 III is a cool giant. The axes must not be collapsed into mutually exclusive labels such as “red dwarf” and “red giant.” See the [MK classification key](https://vizier.cfa.harvard.edu/ftp/cats/i/239/version_cd/docs/vol11sp.pdf) and [NASA's overview of stellar types](https://science.nasa.gov/universe/stars/types/).

Keep mass, radius, luminosity and spin as the authoritative physical body values. Effective temperature is derived from luminosity and radius unless a future physical model provides a supported generated temperature. Classification is a generated population target and an inspectable MK-style interpretation of the resulting physical values, not a second mutable source of truth. The label is an approximation based on generated physical properties; the game does not claim to perform spectral-line classification.

**DECIDED.** Stellar population priors are independent of system-architecture profile weights. Solar-like, compact-rocky, giant-rich and multiple-star tendencies continue to control their system and planet distributions; enabling a planetary architecture profile must not be the only way to widen the stellar population. A separate normalized stellar population setting samples class-conditioned stellar properties. Its ordinary default favors low-mass main-sequence stars, includes solar-type and hotter main-sequence stars at lower weights, and allows a smaller evolved-star population. Exact weights remain **PROVISIONAL** until visual review.

The current implementation supports all 35 ordinary O–M MK groups across luminosity classes I–V. Generation draws a class target, then samples a coherent mass, radius and luminosity tuple within class-conditioned support. Main-sequence relations are not extrapolated to giants. Effective temperature, display color and the shared property-derived surface profile follow from the resulting physical tuple. Existing population weights remain unchanged and new groups currently have zero default weight; default tuning is a later review. Brown dwarfs, white dwarfs, neutron stars and black holes are separate body kinds, not ordinary MK groups; their accepted M1 generation and visual state is summarized in the [M1 final report](../milestones/M1-final.md).

Draw class and within-class physical parameters from stable per-system, per-star, per-stage random streams. Profile changes and unrelated generation stages must not perturb existing draws. Preserve deterministic generation and provenance as required by [§5.5](#55-determinism-and-evolution). The generated class prior is a population preference, not a promise that every system contains one of each class.

**DECIDED — star-like object generation.** Single-center systems draw an object kind from independent game-population weights: ordinary star 90, brown dwarf 4, white dwarf 3, neutron star 2 and black hole 1, normalized at resolution. These are discovery/gameplay weights, not a stellar census. Brown dwarfs, neutron stars and black holes are restricted to single-center systems; multiple-star architectures contain ordinary stars. White-dwarf companion systems are not supported by the current generator, so white dwarfs are also sampled only for single-center systems until mixed-kind multiple systems are implemented. The ordinary MK prior is then used only when the selected kind is `BodyKind::Star`.

Black holes always receive an accretion disk in normal generation; neutron stars receive one with an independent 50% chance. Neutron-star disks use a fallback-debris source. Black-hole disks use a seeded 50/50 fallback-debris versus ambient-capture source tag; this source mix is an explicit game prior, not an observational rate. Both disk luminosity priors are log-uniform over 10^-4–10^-1 of Eddington. Neutron-star disk outer radii are log-uniform from 10^7 to 4×10^9 m; black-hole outer radii are log-uniform from 10^3 to 10^5 gravitational radii (`GM/c^2`). Neutron-star disks begin at the stellar surface; black-hole disks begin at the nonrotating ISCO, 6 `GM/c^2`. The radius and luminosity ranges are provisional engineering priors, with the neutron-star outer-radius support informed by fallback-disk models and the black-hole support chosen as a compact stellar-scale game range. These physical values are separate from display-space disk size. For systems with a physical disk, generated planet periapsides must remain beyond 1.5 times its physical outer radius. The sampled semimajor-axis lower bound is increased using the configured maximum eccentricity to preserve that clearance over the full orbit.

The current habitability screen uses bolometric flux and orbital stability only. Compact-object disk luminosity contributes to flux, but the screen does not model X-ray or particle radiation, transient accretion states or other disk-related surface hazards. A compact-object "habitable" result therefore remains a heuristic candidate, not an assessment of safe surface habitability.

Renderer-facing behavior for ordinary stars is summarized in [stellar appearance](stellar-appearance.md). Accepted visuals and generator integration for brown dwarfs and compact remnants are summarized in the [M1 final report](../milestones/M1-final.md).

### 5.3 Cinematic generation and highlight systems

**DECIDED — realism-biased defaults with optional highlights.** Ordinary universe generation uses realism-biased profiles and distributions. These remain the basis of bulk generation whether the optional **Cinematic** setting is off or on; the setting must not upweight rare features in the ordinary population.

When enabled, Cinematic ensures that generated content includes selected highlight systems or worlds alongside the ordinary population. It may expose feature subtoggles so players can request particular kinds of highlights independently. Examples include a stable close-pair binary or hierarchical triple with a planet from which both stars are conspicuous, and a scenic gas giant with especially expansive rings. Highlights are intentionally surfaced exceptions, not evidence that the underlying population commonly has those features.

Keep the guarantee at the composition layer, separate from ordinary system-architecture profile weights and stellar-population priors. Changing the Cinematic setting must not change the ordinary systems produced from the same seed, base settings and generator version. Highlight generation and selection must be deterministic and use isolated random streams. Highlights should retain coherent physical records and pass the same structural, numerical and applicable orbital-stability checks as ordinary content; the mode guarantees their presence or discovery, not altered stellar luminosities or invalid orbits.

The exact guarantee scope (for example, per generated universe, batch or discovery set), number of highlights, subtoggle set, and whether the system selects constrained candidates or adds separately identified showcase content remain **OPEN**. If separately added content changes population totals, expose its provenance so population statistics can distinguish it from the ordinary generated sample.

### 5.4 Orbits and time

Use generation-time established orbits with cheap runtime position evaluation. Runtime orbital motion is a hierarchy of fixed Keplerian ellipses with analytical/semi-analytical phase evaluation; do not integrate gravitational interactions per frame. For generated scenarios, realistic profiles should favor plausible ordering, sizes, periods and non-intersecting orbital envelopes, but these are profile tendencies rather than universal hard limits. Major moons around hosts with generated rings must remain outside the complete ring annulus, including authored gaps, with conservative satellite-Hill clearance over their full eccentric orbit. Generation may use more involved calculations to derive the runtime parameters.

No runtime N-body integration, continuous gravitational field simulation or general rigid-body physics is required. One-time generation may use more involved orbital fitting or simulation, even N-body methods, when that produces stable parameters that are cheap to evaluate at runtime. Physical radius, mass, gravity and distances should be distinct from exaggerated display scale or camera coordinates. Use an explicit game/sandbox time and configurable presentation time scale, not real wall-clock time as a source of world truth.

The physical model must represent multiple stars and moons, including hierarchical systems such as a close binary with a more distant third star orbiting their shared barycenter. Use explicit orbital-frame/barycenter nodes where needed so analytic orbits compose through the hierarchy; these nodes need not be visible celestial bodies, but their mass and coordinate semantics must be explicit. The model is not a runtime N-body simulation and does not claim long-term stability. Every celestial body also has a spin pole, signed angular speed and phase at the simulation epoch. Define the pole in the system reference frame, phase about the body's local spin axis in radians at the declared epoch, and signed angular speed in radians per second. Evaluate orientation analytically from those values and sandbox time, including tilted and retrograde rotation.

Keep physical values separate from profile preferences and display transforms. Realistic generation profiles should draw correlated stellar and orbital parameters from reference distributions (for example, stellar sequences and Solar-System-informed orbital ranges). A profile is a prior, not a locked system class: profiles may be blended, and explicit settings or ordinary random variation may yield unusual or unrealistic but representable systems. Structural validity and numerical safety are hard requirements; astrophysical plausibility is not. Generation may perform expensive calculations once to produce simple runtime parameters.

### 5.5 Determinism and evolution

The same seed, normalized settings and generation version must reproduce the same base world in the defined supported environment. Derive per-system, per-body and per-stage random streams from stable IDs and domain tags so unrelated generation order or parallel scheduling does not perturb existing objects. Use an explicitly chosen reproducible PRNG and stable seed derivation, not a process-randomized hash or an unspecified default RNG.

Record generator versions and parameters. Start with repeatability in a pinned build and platform; promise exact cross-platform floating-point or GPU output only if explicitly tested. CPU authoritative geography must not depend on nondeterministic GPU rendering. Maintain regression fixtures for representative seeds.

A seed is not a save format by itself. Future saves must preserve player modifications and any generated baseline data that cannot safely be reconstructed after generator changes. Versioned algorithms, baseline snapshots or migration policies are future choices; do not silently regenerate established worlds with incompatible rules.

### 5.6 Celestial-body naming

**DECIDED — generated names (not implemented).** Planets, moons and minor moons are intended to receive names by weighted random selection from offline, static name lists rather than from an online service. The lists may cover themes such as mythologies (Greek, Chinese, Mesopotamian, Polynesian and others), historical figures (including scientists, generals, statespeople and businesspeople), and cultural identities at both broad and local scales (for example, Italian, German, Bantu, Arabian, Venetian, Florentine or Singaporean).

Lists must use an easy-to-edit plaintext or similarly lightweight format. The game discovers available lists in a designated folder and displays and uses the discovered lists without requiring each list to be registered in code. The exact file format and schema remain open until implementation.

An entry may include optional conditional weight modifiers based on attributes of the body being named. These modifiers can increase or reduce an entry's chance, or make it ineligible for a body; for example, a name could be restricted to gas giants, exceptionally hot planets or bodies in the system's outer regions. The supported attributes and modifier rules can evolve as the generation model develops.

When naming controls are introduced, players can choose which lists are active as a global default and override that choice for an individual system. This allows different systems to use distinct naming themes. The UI must also allow players to rename any game object arbitrarily; generated names are defaults, not restrictions on player-authored names.

