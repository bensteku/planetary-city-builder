# Ring systems

**Status** — Owner-directed design specification. The global 35% gas-giant occurrence rate, physically conditioned variation and default startup showcase requirement are decided. Step A generation and inspection are implemented. The first Step B shader implementation is ready for owner visual review; Step C remains unstarted. Some profile distributions and shader treatments remain provisional.

**Purpose** — Specify seeded, inspectable ring systems for gas giants, including plausible generation bounds, system-view presentation, shader detail across zoom levels, lighting and verification. Ring particles remain an implicit visual population.

This document complements [world generation](design/world-generation.md), [rendering and navigation](design/rendering-and-navigation.md), [technical architecture](design/technical-architecture.md), and the [typed command and inspection contract](command-control.md). Those documents remain authoritative for project-wide invariants.

## 1. Goals and boundaries

**DECIDED.**

- Start with ring systems around gas giants. Keep rings as host-level generated data.
- Ring occurrence frequency must be settable through generation settings. Each eligible gas giant gets a reproducible occurrence draw unless a scenario explicitly forces a host to be ringed.
- Ring attributes such as radial width, color/material, bands, gaps and optical depth vary between systems through stable seeded sampling. The sampled result must respect host, orbit and material constraints.
- Align the ring plane to the host's equator using the host spin pole. Ring dimensions follow the host's mapped radius in adaptive and presentation views; physical-scale views use the physical radial extents.
- Major moons may overlap or appear embedded in rings in the first visual pass. Moon-cleared gaps, shepherding, wakes and detailed ring exchange are out of scope until the overlap is reviewed.
- Ring particles are shader-rendered visual samples. Do not create individual authoritative particle bodies, allocate a full ring particle buffer or run ring-particle N-body simulation.
- Keep low- and medium-zoom rings as a flat annular visual. At high zoom, use virtual 3D facets and normals fixed in ring-local coordinates, so flecks look three-dimensional as the camera rotates and their lighting response changes continuously; do not add geometric thickness to the disk or instantiate 3D particle objects.

**DECIDED startup showcase requirement.** Once ring generation is implemented, the fixed system loaded by the default release startup, currently launched with **cargo run --release**, must always display a ring on its innermost gas giant. Implement this as a deterministic startup-scenario generation override that selects the innermost gas giant by physical orbital distance. Keep the general occurrence setting active for other eligible hosts. Do not hard-code a current planet index or make every gas giant ringed solely to satisfy this fixture. Pass the override through normal generation configuration before the system is generated, and report it in generation provenance/inspection.

**PROVISIONAL.** Use generation-time calculations, compact versioned records and deterministic runtime evaluation. Prefer a visually legible result when a scientific approximation conflicts with the intended presentation, while keeping physical values and presentation adjustments distinguishable.

## 2. Generated ring data and physical constraints

### 2.1 Occurrence frequency and deterministic variation

Expose `ring_system_probability` in generation overrides, validated to a finite range from zero to one. Its default is a flat global 35% chance per gas giant; it does not vary by profile and never applies to rocky planets or moons. Sample each host from its own stable random stream keyed by system seed, stable host ID and a ring-generation stage. This makes the frequency reproducible and prevents unrelated generator changes from reshuffling ring outcomes.

The general probability remains a population control. A forced-host selector is a separate generation override for repeatable scenarios, including the default startup showcase. Resolve the startup selector by ascending physical semimajor axis, with stable body ID as a deterministic tie-break. If the required selector cannot resolve to a gas giant, report a generation/configuration error rather than silently presenting a ring on another body.

### 2.2 Profile fields

A compact ring record should include enough resolved information to reproduce and inspect the generated system:

- Stable host ID, ring seed and profile/generator version.
- Inner and outer radial extents in meters.
- A bounded material/composition family, albedo/color range and roughness/particle reflectance controls.
- A compact radial optical-depth profile: baseline normal optical depth, broad gap intervals, and seeded clumping strength.
- Seeded grain scale, clump scale and facet/normal controls used by the shader to create view-dependent depth cues; these are presentation parameters, not individually resolved particle sizes.
- Any art-direction multipliers that alter physical presentation, clearly distinguished from derived physical values.

Represent radial bands/gaps with a small fixed maximum or a compact deterministic profile. Do not persist a large unique mesh, texture or grain list as authoritative ring data. Shader parameters should be derived from this compact record.

### 2.3 Plausibility-conditioned profile sampling

Random variation must be conditioned on the host's physical values, composition choices and available stable circumplanetary region. Shared Hill and fluid-Roche estimators live in the generation `orbit_limits` module; feature-specific placement policies use those estimates without duplicating their formulas. For a gas giant orbiting a star, a Hill-radius approximation is:

- Hill radius ≈ host orbital pericenter distance × cube root of (host mass / (3 × perturbing-star mass)).

For a fluid satellite-density approximation, a Roche scale is:

- Roche radius ≈ 2.44 × host radius × cube root of (host density / ring-material density).

These are useful priors and bounds, not universal hard laws for every ring. The Hill estimate uses total stellar mass as a conservative perturbing mass in multiple-star systems; the outer edge must remain inside 0.3 of the resulting Hill radius. For visual clearance, the sampled inner edge now ranges from 1.20 to 1.296 host radii, outside the solid surface. This sits near the inner boundary of Saturn's C ring and Jupiter's halo while leaving more visible space above the planet than the previous 1.03–1.1124 range; it is an art-directed prior, not a universal ring boundary. Material density is sampled by family: water ice 450–1,000 kg/m³, dusty mix 1,000–2,200 kg/m³ and silicate rock 2,200–3,600 kg/m³. The Roche scale shapes the radial extent using optical depth as a simple density proxy: profiles with normal optical depth at least 0.9 cap their Roche extension between 0.9 and 1.2 times the Roche radius; sparser profiles may extend between 1.2 and 2.0 times it. The final cap is the smaller of this Roche-informed extent and 0.3 of the Hill radius. Do not require every ring edge to lie inside the Roche radius.

Moon orbit planning uses the same Hill-radius estimator and stable fraction. Its existing minimum inner clearance (2.5 host radii or three maximum moon radii, whichever is larger) remains a separate moon-placement policy. The shared fluid-Roche helper accepts the satellite-material density and is available for the follow-on moon design; this Step A change does not revise that policy.

Sample outer radius logarithmically from at least 1.2 times the inner radius to the remaining Roche/Hill cap. Choose zero to four non-overlapping gap intervals with bounded positions and widths; all intervals fit within the generated annulus. Vary material appearance within bounded families (icy, dusty or rocky) rather than assigning unconstrained colors independently of composition.

Keep rotational motion physically linked to the generated radii and host mass. Derive local Keplerian angular speed as sqrt(G × host mass / r³), so different systems naturally receive different orbital speeds; seed each profile's initial azimuthal arrangement and phase independently. Do not sample an unrelated free rotation rate. If a later art-direction speed multiplier is needed, constrain it around the derived rate, report it as a presentation approximation and keep it separate from the physical orbit rate.

Generation must terminate in bounded work. If a host has no valid radial interval after the physical constraints are applied, omit its optional ring system with an inspectable outcome; do not generate non-finite or out-of-range values. Update the generator version and keep ring random streams independently keyed.

## 3. Ring appearance and zoom detail

### 3.1 Annular geometry and shared radial structure

Render each ring system as an annular surface with a dedicated procedural shader. The same seeded radial optical-depth/material profile drives all zoom levels:

1. **Distant system view:** filtered smooth annulus with readable broad bands, divisions and gaps.
2. **Intermediate view:** grain, streaks, clumps and density variation emerge without aliasing.
3. **Close view:** a stable ring-local field of particle-like icy or rocky flecks/chunks appears with varied color, roughness and simple facet/normal cues defined in ring-local coordinates. Let the ring-grain field become legible from a greater camera distance than a dedicated minor-body close-up.

Use ring-plane radius and azimuth as the material domain. A seeded hash/cell field or blue-noise-like distribution can place visual particle samples without storing particle records. Keep close-view detail tied to stable ring coordinates so camera movement does not make grains crawl or reshuffle.

### 3.2 LOD and smooth transitions

Select detail from projected size and screen-space footprint, not a few hard camera-distance thresholds. Use derivatives such as fwidth, or equivalent filtering, to determine whether radial divisions, clumps and grains occupy enough pixels to resolve. Filter subpixel structure into its average density/color and fade fine samples in as they become resolvable.

Blend neighboring levels over a continuous pixel-size range. Use complementary contributions with matched average optical depth and premultiplied color so transitions do not pop, flash or change the apparent ring mass. Preserve the same seeded global profile through every blend. Keep ring geometry and shader evaluation bounded by the visible annulus and a fixed per-fragment sample budget.

Keep low- and medium-zoom rings as a flat annular surface. At high zoom, shade particle-like flecks with virtual facet normals fixed in ring-local coordinates and evaluate them against the current light and view directions, so their highlights and shading change as the camera rotates. Use screen-space filtering for raster coverage at low elevation; do not extrude the annulus or add geometric thickness to the particle field.

### 3.3 Differential orbital motion

The particle-like pattern is visual, not individually addressable. Advance it by differential orbital motion: local angular speed depends on ring radius and host mass rather than applying one rotation rate to the whole texture. The pattern at simulation time must be derived from seed/profile and absolute sandbox time, so seeking to the same time reproduces the same appearance without integration drift.

Use f64 CPU calculations for wrapped phases before uploading shader uniforms; avoid multiplying large elapsed times by angular rates in shader f32. A fixed-size radial phase table can give the shader a smooth, bounded approximation of phase across the annulus. Filter radial phase changes finer than the projected pixel footprint. Keep radial optical-depth bands anchored to their generated profile while non-axisymmetric flecks/clumps orbit and shear.

## 4. Orientation, display scale and occlusion

Use the host's spin pole to construct a stable equatorial ring frame. Do not rotate the ring texture with the host's prime-meridian phase: the disk plane follows the pole, while its material pattern follows the ring's orbital motion.

Place the ring proxy at the host's current display-space position and derive its displayed radial scale from the host's current mapped radius. In adaptive and presentation modes, this makes the ring part of the parent body's overall silhouette. In physical-scale mode, the same mapping recovers the ring's physical radii from its stored SI extents. Do not add a separately tuned ring scale that allows it to drift away from the host or its moons during scale transitions.

Use opaque planet depth to resolve the near and far parts of the annulus correctly. Ring fragments behind the planet should fail the depth test; front-side fragments should composite over it. Test above-plane, low-elevation/edge-on and backlit views, as well as scale-mode transitions. Major-moon overlap is accepted for the initial pass. Minor moons inside rings should appear only at zoom levels where their geometry and nearby grains can be presented together convincingly; sample those grains from the host ring field rather than creating a separate local particle population.

## 5. Lighting and depth cues

**PROVISIONAL visual techniques.** Use the flat annular surface, opacity structure and lighting to make the ring read as a particulate disk rather than a solid halo:

- Vary optical depth with radius. Dense bands partially obscure the planet or far-side ring; gaps and sparse ringlets reveal what lies behind. Derive viewing-angle path opacity from normal optical depth and the ring-plane incidence, with a bound near edge-on views.
- Light particles from the system star with material response varying by composition, roughness, illumination angle and view angle. A restrained phase-angle term can suggest backscatter/opposition brightening without full radiative transfer.
- Compute the host planet's shadow across the ring plane and the ring's shadow on the host with analytic opacity masks or similarly bounded shader approximations before considering shadow maps.
- Add subtle ringshine only after the direct-light, occlusion and shadow result is visually reviewed. It should remain weaker than direct lighting and be profile-driven.
- Add moon shadows only if they are visually useful after the first pass.
- Use virtual facet/normal cues for close-view grains, derived in ring-local coordinates and shaded against current light and view directions. Keep the disk visually planar; no geometric thickness is needed for the flecks to read as three-dimensional.

NASA Cassini observations of Saturn's ring shadows, ringshine and phase-dependent brightness motivate these cues but are not requirements for a complete particle-scattering model. See [NASA on ring shadows](https://science.nasa.gov/photojournal/rings-and-shadows/), [NASA on shadows across the rings](https://science.nasa.gov/resource/shadows-everywhere/), [NASA on ringshine](https://science.nasa.gov/photojournal/light-and-dark-tricks/), [Cassini observations of ring opposition brightness](https://www.sciencedirect.com/science/article/pii/S0019103513003849), and [NASA's overview of Saturn's rings](https://science.nasa.gov/mission/cassini/science/rings/).

## 6. Shared controls and inspection

Expose ring generation settings through the existing typed generation configuration and regeneration action. Do not add ring-only UI or script paths that bypass normal validation. A forced-host selector used by the default startup showcase must also pass through this generation configuration path.

Extend read-only game.inspect output to include:

- Host ID and ring presence/absence outcome.
- Ring seed/profile/generator version and whether occurrence was sampled or forced.
- Inner/outer physical radii, radial optical-depth/band/gap parameters, material family and composition-related controls.
- Seeded grain-scale/facet parameters and any screen-space filtering controls useful for visual debugging.
- Current presentation LOD/transition weight and display-scale mapping when useful for visual debugging.
- Derived local orbital rate and current wrapped phase at representative radii when useful to diagnose motion.

Use stable domain IDs, not runtime ECS handles. game.describe should report generation parameter names, ranges and physical units. Do not add direct player ring manipulation unless it is defined as a supported game action and exposed through this same typed contract.

## 7. Implementation order and review gates

These proposed work boundaries prioritize a ring-only first win and keep moon population and close-up work independent.

### Step A — Seeded ring profiles and generation

- Add bounded ring-profile records and eligible-host occurrence frequency to generation configuration.
- Sample profile attributes from independent host-keyed streams and constrain radial bounds with host radius, density, Roche scale and Hill stability.
- Add the forced innermost-gas-giant startup fixture to the default release scenario through normal generation configuration.
- Expose generation outcomes and profile parameters through game.inspect/game.describe.
- Verify same seed/config/version reproduction and a batch of generated bounds, materials, widths, gaps and occurrence frequency.

**Review gate:** Configured occurrence frequency is reflected across reproducible generated batches; profiles vary while remaining inside host-surface/Roche/Hill-informed constraints; default cargo run --release always generates a ring profile for its innermost gas giant; inspection explains each generated/forced result. Step B makes that profile visible.

### Step B — Annulus shader and zoom transitions

- Add a dedicated annulus material/shader, shared mesh and host-linked presentation proxy.
- Implement filtered distant bands, intermediate clumping and close particle-like chunks from the same seed/profile.
- Integrate ring orientation and radial scale with the host spin pole, current body display radius and every scale mode.
- Add deterministic differential orbital motion from sandbox time and host mass.

**Review gate:** Ring bands and bounds remain aligned with host and satellites across scale modes; the particle pattern is stable under camera motion and time seeking; all three LODs transition smoothly without visible popping or pattern crawl; particle facets retain a convincing 3D lighting response as the camera rotates.

**Current implementation for review (provisional, 2026-12-05):** The Bevy material uses one shared 512-segment flat annulus only as raster coverage; a ring-specific WESL shader supplies the seeded bands, optical depth, gaps, clumps and particle-like flecks. Close flecks are shader cells with ring-local virtual normals, not meshes or thickened geometry. The renderer currently multiplies the generated grain scale by 3.0 for legibility and applies a minimum diffuse fill of 0.08 after PBR lighting; both are presentation adjustments, not physical particle measurements or albedos. It also uses the host's bounded presentation illumination gain. In the fixed seed-42 startup system, `planet-1`'s ring projects to about 0.92 px in the full overview and is therefore subpixel; when focused at 1.74 display units, its projected radial width is about 104 px and the shader detail is visible. These captures validate shader loading and basic appearance, not every Step B review criterion. Owner visual review remains open.

**Shader visual-review pass (2026-12-05):** The first owner capture read as a textured geometric band, with weak radial structure and no visible breakup into particles. The shader now combines filtered broad optical-depth zones, seeded narrow ringlets, sheared mid-scale streaks and clumping, and irregular polygonal shader flecks with virtual normals. The close LOD fades the continuous annulus into the shader flecks; no particle meshes or geometric thickness were added. In the release seed-42 capture at an 87 px projected radial width, the annulus shows clearer radial structure and the owner reports a substantial improvement. Close particle appearance remains provisional: current navigation frames the host rather than a ring sector, so the high-zoom view is deferred until a minor-object close-up can frame the ring interior. The default generated inner edge is 1.06 host radii and its radial extent is 1.31 host radii; the inner-edge distribution remains open for owner direction because it reads too close to the planet. Step B is not complete.

**Pseudo-gap particle-density correction (2026-12-05):** The outer-planet review capture showed jagged flecks inside narrow shader-generated ringlets. Close-fleck occupancy and opacity now follow the filtered radial density, including ringlet and authored-gap masks, so both the count and brightness of flecks taper in low-density lanes. `cargo check` and release shader loading passed. A usable visual recheck remains pending: RPC captures from the latest run were black both at the focused outer planet and under temporary neutral debug fill, so they could not verify this visual correction.

**Fixed radial gaps under orbital motion (2026-12-05):** Owner review observed that the pseudo-gaps appeared to wander as simulation time advanced. The time-varying Keplerian clump field had been multiplying optical depth and thereby moving the apparent gap profile. Radial optical depth is now derived only from the seeded, static band and gap masks. Time-varying clumps affect shading and shader-particle placement only where the static radial profile is dense; the close-LOD transition retains the static smooth profile in sparse lanes. Release shader loading and `cargo check` passed. A paired-time visual capture remains pending, so the visual behavior still needs owner review.

**Moving-artifact follow-up (2026-12-06):** The owner still observed apparent gaps moving after the prior separation passes. The phase-shifted angle had remained in the clump/streak coordinates, so those detail patterns still moved with sandbox time. Clump and streak fields now use static ring-local coordinates; the annulus color, optical depth, and particle fill mask are static; and time-varying per-cell dropout is removed. Phase samples affect only the particle coordinate/appearance field. The phase-quality uniforms had been zeroed in that earlier pass; the phase-alias correction below restores them only for safely fading particle motion.

**Phase-table alias correction (2026-12-06):** Read-only inspection of the default seed-42 outer giant at 2,992,114.83 simulated seconds (86,400x time scale) found a ring span of 28.10–57.54 million meters and host mass 1.05181e26 kg. With 32 radial phase samples, adjacent samples should differ by 81.87 radians; wrapped shortest-arc interpolation reduces that to 0.19 radians, discarding 13 turns. The CPU phase-quality calculation correctly returns zero above its 3.1-radian limit, but the prior presentation code sent zero diagnostics unconditionally, so the shader still used aliased phases for the grain coordinates. The renderer now passes phase quality, screen visibility and epoch phase; the shader circularly blends dynamic phase toward epoch phase as samples become unsafe. Static radial bands/gaps are unchanged. `cargo fmt --all --check`, `cargo check --features dev-control --locked`, and release shader loading passed. A paired-time visual confirmation remains open.

### Step C — Shadows, visual review and follow-up

- Evaluate host shadows on the disk, disk shadows on the host, edge-on treatment and front/behind occlusion.
- Allow major moons to overlap and review that result before considering gaps or wakes.
- Consider ringshine only if it improves the night-side result without obscuring direct lighting.
- Capture fixed-seed overview, intermediate, close, edge-on and backlit views for owner review.

**Review gate:** The ring reads as a thin, lit particle system from representative angles and scales; projected transitions and shadows are visually coherent; inspection matches the rendered profile and current LOD.

**Wake investigation is deferred.** A later owner-directed visual study may evaluate whether any moon sizes/orbits warrant an analytic density perturbation. It should establish legibility, continuity through movement and LOD changes, and cost before a wake feature is committed. Pan's interaction with Saturn's Encke Gap is a reference example, not a required template. [NASA's Pan overview](https://science.nasa.gov/saturn/moons/pan/).

## 8. Verification and performance direction

When implementation is authorized, verify:

- Repeated generation with the same seed, settings and generator version reproduces occurrence results, profiles, physical values and resolved radial structure.
- Profile extents are finite, outside the host surface, and below the chosen conservative Hill stability bound; dense/sparse structures have the intended Roche-relative tendencies.
- Configured frequency matches seeded batch statistics without depending on generation order; forced startup selection resolves to the innermost gas giant.
- Ring plane orientation agrees with the host spin pole, including tilted hosts, and the pattern does not inherit prime-meridian rotation.
- Screen-space filtering and LOD transitions preserve a single seeded profile without popping, crawling or subpixel aliasing.
- The ring remains registered with host positions/radii across all scale modes and uses correct near/far planet occlusion.
- The default release startup displays a ring on its innermost gas giant; game.inspect and normal generation controls expose the same result and provenance.

**System-view performance direction (owner, 2026-12-05).** The current system view has ample performance headroom, including on weaker systems. Do not make GPU profiling, optimization or texture baking an acceptance gate for ring work while that remains true. Keep shader work bounded as ordinary engineering practice; revisit measurement only if visible slowdown appears or later scene additions materially change the workload. This document makes no measured GPU-cost claim.

## 9. References

- [NASA's Cassini overview of Saturn's rings](https://science.nasa.gov/mission/cassini/science/rings/)
- [Rings and Shadows — NASA Photojournal](https://science.nasa.gov/photojournal/rings-and-shadows/)
- [Shadows Everywhere — NASA Science](https://science.nasa.gov/resource/shadows-everywhere/)
- [Light and Dark Tricks — NASA Photojournal](https://science.nasa.gov/photojournal/light-and-dark-tricks/)
- [The opposition effect in Saturn's main rings as seen by Cassini ISS](https://www.sciencedirect.com/science/article/pii/S0019103513003849)
- [Pan — NASA Science](https://science.nasa.gov/saturn/moons/pan/)
- [World generation](design/world-generation.md)
- [Rendering and navigation](design/rendering-and-navigation.md)
- [Technical architecture](design/technical-architecture.md)
- [Scene command and scenario API](command-control.md)
