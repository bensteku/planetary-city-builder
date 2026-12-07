# Ring systems

**Status** — Owner-directed design specification. Step A generation and inspection are implemented. Major moons remain outside the complete dense ring annulus with conservative Hill-radius clearance; authored gaps do not permit moon orbits through the ring system. Diffuse dust clouds are out of scope. Step B's smooth distant/intermediate annulus is accepted. The selection-independent close particle field runs in the annulus fragment shader, with parent/child detail tiers, seeded static ring-local coordinates, virtual normals and complementary local alpha; it creates no particle mesh or draw batch. Its visual thresholds remain provisional, and GPU frame-time measurements remain outstanding. Step C's analytic shadows and ringshine are implemented and visually reviewed in fixed-seed views. Moon eclipse geometry follows the current display-space bodies and apparent stellar disc while stellar flux weights remain physical; ingress and egress have been visually reviewed in adaptive mode. Differential Keplerian particle motion is the next planned ring task, before minor-body interactions. Moon-created gaps, wakes and moon-cast shadows remain unimplemented. Some profile distributions and lighting controls remain provisional.

**Purpose** — Specify seeded, inspectable ring systems for gas giants, including plausible generation bounds, system-view presentation, shader detail across zoom levels, lighting and verification. Ring particles remain an implicit visual population.

This document complements [world generation](design/world-generation.md), [rendering and navigation](design/rendering-and-navigation.md), [technical architecture](design/technical-architecture.md), and the [typed command and inspection contract](command-control.md). Those documents remain authoritative for project-wide invariants.

## 1. Goals and boundaries

**DECIDED.**

- Start with ring systems around gas giants. Keep rings as host-level generated data.
- Ring occurrence frequency must be settable through generation settings. Each eligible gas giant gets a reproducible occurrence draw unless a scenario explicitly forces a host to be ringed.
- Ring attributes such as radial width, color/material, bands, gaps and optical depth vary between systems through stable seeded sampling. The sampled result must respect host, orbit and material constraints.
- Align the ring plane to the host's equator using the host spin pole. Ring dimensions follow the host's mapped radius in adaptive and presentation views; physical-scale views use the physical radial extents.
- Major moons must remain well clear of the entire ring system, including authored gaps. Their complete eccentric orbit must stay outside the outer ring edge with clearance for the maximum supported moon mass. This avoids dense-ring passage and keeps later moon atmospheres and surface landings independent of ring interaction. Ring gaps are visual structure and do not count as orbital slots. Moon-created gaps, shepherding, wakes and detailed ring exchange remain future work for minor bodies.
- Dense main rings are the only ring type in this game. Diffuse dust clouds such as Saturn's E ring and Jupiter's gossamer ring are out of scope; major moons will not be generated as embedded sources or occupants of those clouds.
- Ring particles are shader-rendered visual samples. Do not create individual authoritative particle bodies, allocate a full ring particle buffer or run ring-particle N-body simulation.
- Keep full-planet and distant ring views as the accepted flat annulus. When camera proximity and projected size warrant it, blend only the camera-near annulus region into seeded ice/rock impostors; farther sectors of the same ring stay smooth regardless of selection. Their ring-local positions are stable, their silhouettes and virtual normals respond to camera orientation, and subpixel particles fade back to the annulus. Do not add geometric thickness to the ring disk or create authoritative particle entities.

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

Moon orbit planning uses the same Hill-radius estimator and stable fraction. Its existing minimum inner clearance (2.5 host radii or three maximum moon radii, whichever is larger) remains a separate moon-placement policy. Every major-moon orbit must also remain beyond the dense profile's outer edge, leaving three Hill radii estimated using the maximum configured moon mass. The bound uses the maximum allowed moon eccentricity, so the moon's periapsis remains clear throughout its analytical cycle. Authored radial gaps do not reduce this exclusion interval. If the ring and stable Hill boundary leave no valid interval, that host contributes no major-moon capacity. The shared fluid-Roche helper accepts the satellite-material density and is available for the follow-on moon design.

Sample outer radius logarithmically from at least 1.2 times the inner radius to the remaining Roche/Hill cap. Choose zero to four non-overlapping gap intervals with bounded positions and widths; all intervals fit within the generated annulus. Vary material appearance within bounded families (icy, dusty or rocky) rather than assigning unconstrained colors independently of composition.

Keep rotational motion physically linked to the generated radii and host mass. Derive local Keplerian angular speed as sqrt(G × host mass / r³), so different systems naturally receive different orbital speeds; seed each profile's initial azimuthal arrangement and phase independently. Do not sample an unrelated free rotation rate. If a later art-direction speed multiplier is needed, constrain it around the derived rate, report it as a presentation approximation and keep it separate from the physical orbit rate.

Generation must terminate in bounded work. If a host has no valid radial interval after the physical constraints are applied, omit its optional ring system with an inspectable outcome; do not generate non-finite or out-of-range values. Update the generator version and keep ring random streams independently keyed.

## 3. Ring appearance and zoom detail

### 3.1 Annular geometry and shared radial structure

Render each ring system as an annular surface with a dedicated procedural shader. The same seeded radial optical-depth/material profile drives its system-view appearance and analytic shadows:

1. **Distant system view:** filtered smooth annulus with readable broad bands, divisions and gaps.
2. **Intermediate view:** filtered broad and fine radial variation adds depth without fleck hatching, angular distortion or visible crawling.
3. **Close view:** blend a bounded, camera-near ring patch into seeded particle impostors while distant parts remain on the smooth annulus. Camera proximity and projected particle size alone control the layer; body selection does not gate it.

Use ring-plane radius and azimuth as the material domain. Seeded radial fields, authored gaps and particle-cell coordinates remain fixed in ring-local coordinates. The annulus fragment shader samples a jittered parent field with cell spacing of 0.0078125 outer radii and a finer child field at 0.202 of that spacing. Close detail fades in over a projected parent diameter of 1.5–3.5 pixels; parent-to-child weights transition over 5–8 pixels so the finer particles appear only after they can resolve. Generate no per-particle entities, CPU mesh buffers or draw calls.

Sample authored gap density at each stable parent and child cell center, square it, and apply the 0.025 minimum cell-occupancy probability at a gap center. Child cells are sampled independently so dense parent cells do not fill narrow gaps. Coverage also attenuates grains that extend into gaps, with a 0.30 visibility floor for occasional wayward particles. Particle spacing and silhouette size remain separate presentation controls; the estimated parent grain diameter uses 0.42 and 0.90 scale factors, while the shader lattice spacing remains 0.0078125 outer radii.

### 3.2 LOD and smooth transitions

Select detail from projected size and screen-space footprint, not a few hard camera-distance thresholds. Use derivatives such as fwidth, or equivalent filtering, to determine whether radial divisions occupy enough pixels to resolve. Filter subpixel structure into its average density/color and fade intermediate radial variation in smoothly.

Blend distant and intermediate contributions over a continuous pixel-size range. Use complementary contributions with matched average optical depth and premultiplied color so transitions do not pop, flash or change the apparent ring mass. Preserve the same seeded global profile through every blend. Keep ring geometry and shader evaluation bounded by the visible annulus.

Keep the annulus itself flat at every zoom. In close views, a seeded irregular particle mask and virtual surface normal are evaluated at each annulus fragment. Their shading suggests rounded, uneven objects as the camera rotates, without adding geometric thickness or actual particle depth. Use a cubic residual for annulus opacity so it recedes faster during the transition. Fade each particle in over a wider interval selected by its stable cell seed, avoiding a common sharp contour while preserving stable positions over time. Where the field fully replaces the smooth annulus, its alpha is zero; as particles fade, smooth annulus opacity returns. Give each grain a restrained cap-facing shade and slightly strengthened virtual-normal slope for a readable but subtle depth cue. As zoom moves out, the parent and child tiers dissolve back into the same profile.

### Procedural close-particle field

The shader samples a jittered ring-local cell lattice only where projected size and camera proximity permit close detail. Parent cells use 0.0078125 outer radii spacing; the child field uses 0.202 of that spacing and smaller irregular silhouettes. Cell centers and orientations hash the stable ring seed and cell coordinates, so the pattern does not move with simulation time or camera position. A seeded rotation avoids axis-aligned rows. The particle plane stays exactly on the annulus; the shader changes only the fragment mask, color and virtual normal. This replaces CPU expansion of hundreds of thousands of camera-local sites into quads with work bounded by the annulus's covered fragments.

The cell lattice tests neighboring stable centers, chooses the closest accepted center and shades an uneven ellipse with a rounded virtual normal and seeded color variation. At grazing views, particle silhouettes stretch by at most 2.5 along the ring-plane direction that the camera foreshortens; this is a fragment-space cue only and does not change ring geometry. The parent-to-child transition begins at 5 px and reaches the child field at 8 px parent diameter. Authored gap optical depth controls stochastic cell occupancy with a 2.5% minimum; particle coverage in a gap also uses a 30% visibility floor so isolated grains remain visible without filling the gap. Direct star illumination continues to use the analytic host-planet eclipse test.

`game.inspect` reports the two tier weights, each estimated projected diameter, whether the close field has nonzero weight and distance to the nearest annulus patch. The cell spacing, appearance thresholds and pixel ranges remain presentation tuning values; a further child split is deferred until captures show it is needed. The GPU frame-time effect should be measured on representative hardware before claiming a numerical performance gain.

### 3.3 Differential orbital motion

**Next planned ring work: differential particle motion, before minor-body interactions.** Advect the seeded close particle field azimuthally using the local Keplerian angular speed, Ω(r) = sqrt(GM/r³), evaluated from the host mass and particle radius. This produces coherent rotation with natural differential shear: inner ring material advances faster in angle and linear orbital speed than outer material. Keep the radial optical-depth bands and authored gaps fixed in radius; particle motion must not make those features wander or flicker. Use absolute sandbox time and stable material coordinates so pause, rewind and repeatable captures behave consistently.

Distinguish angular speed from tangential speed when matching a reference: both decrease outward, but Saturn's outer main rings have a lower angular rate than Saturn's spin while their linear orbital speed remains above the equatorial surface's rotation speed. As an approximate check, Keplerian motion at Saturn's 66,900 km inner D-ring edge gives about 23.8 km/s and a 4.9-hour period; at the 136,780 km outer A-ring edge it gives about 16.7 km/s and a 14.3-hour period. Saturn's 10.7-hour rotation corresponds to about 9.8 km/s at its 60,268 km equator. These estimates use the [NASA Goddard Saturn and ring fact sheets](https://nssdc.gsfc.nasa.gov/planetary/factsheet/saturnfact.html) and assume circular two-body Keplerian orbits; they are reference values, not universal ring rules. Do not model radial random-walk drift; it would spread material across gaps and break the analytic Keplerian model. If the moving field later needs more organic variation, investigate small bounded, seeded, zero-mean radial oscillations tied to orbital phase, separately from the first angular-advection pass.

The renderer already calculates and inspects wrapped Keplerian phases at 32 radial samples, but the current shader does not use them to move its seeded particle sites. Its motion-quality fade exists to avoid phase-table aliasing and will need visual review at the intended simulation time scales. Differential motion should be validated as moving particles with stable radial structure, no cell popping or temporal aliasing, and consistent motion through close-up LOD changes.

## 4. Orientation, display scale and occlusion

Use the host's spin pole to construct a stable equatorial ring frame. Do not rotate the ring texture with the host's prime-meridian phase: the disk plane follows the pole, while its material pattern follows the ring's orbital motion.

Place the ring proxy at the host's current display-space position and derive its displayed radial scale from the host's current mapped radius. In adaptive and presentation modes, this makes the ring part of the parent body's overall silhouette. In physical-scale mode, the same mapping recovers the ring's physical radii from its stored SI extents. Do not add a separately tuned ring scale that allows it to drift away from the host or its moons during scale transitions.

If nonlinear adaptive mapping would place a major moon inside its host's displayed ring, apply one uniform presentation-only expansion to the entire parent-relative orbit. Set displayed periapsis beyond the mapped ring edge, moon display radius and a small gap; use the same expansion for position, path, bounds and focus framing. Let the correction shrink with the physical-scale blend and reach exactly one at physical scale. Do not change the generated orbit or physical coordinates.

Use opaque planet depth to resolve the near and far parts of the annulus correctly. Ring fragments behind the planet should fail the depth test; front-side fragments should composite over it. Test above-plane, low-elevation/edge-on and backlit views, as well as scale-mode transitions. A moon's material also receives a finite-star parent-planet eclipse approximation. Evaluate the occulting planet, moon surface, and apparent stellar disc in the same current display-space geometry used by the camera so the eclipse edge follows adaptive scaling; preserve physical distances for relative stellar-flux weights. Dynamic moon-cleared gaps, wakes, moon-cast shadows on rings and gravitational exchange remain future work.

## 5. Lighting and depth cues

**PROVISIONAL visual techniques.** Use the flat annular surface, opacity structure and lighting to make the ring read as a particulate disk rather than a solid halo:

- Vary optical depth with radius. Dense bands partially obscure the planet or far-side ring; gaps and sparse ringlets reveal what lies behind. Derive viewing-angle path opacity from normal optical depth and the ring-plane incidence, with a bound near edge-on views.
- Light particles from the system star with material response varying by composition, roughness, illumination angle and view angle. A restrained phase-angle term can suggest backscatter/opposition brightening without full radiative transfer.
- Compute the host planet's shadow across the ring plane and the ring's shadow on the host with analytic opacity masks or similarly bounded shader approximations before considering shadow maps.
- Add restrained, profile-driven ringshine to the host's night side. Use the illuminated ring sectors, the host surface's visible ring azimuth and latitude, ring-plane stellar incidence, optical depth, and host shadow across the disk to shape it. Preserve host albedo and cloud detail. The fill should be strongest near the terminator and fade toward the anti-stellar region instead of applying a uniform night-side tint. A bounded two-sided particle-scatter approximation may stand in for unresolved facet and vertical-layer transport; do not add geometric ring thickness or claim full radiative transfer.
- Use a finite-star projected-disc overlap test for ring particles and moon surfaces. It gives total eclipses a true umbra and scales the penumbra by the apparent stellar disc. No illumination floor is retained during a total eclipse; indirect light and mutual particle shadows remain unmodeled, as do moon-cast ring shadows.
- Keep generic floating-rubble close-ups in the minor-body presentation. The ring-specific impostor layer is shader-only and local to the camera-near annulus patch, regardless of body selection; the distant and full-planet annulus remains smooth and planar.

NASA Cassini observations of Saturn's ring shadows, ringshine and phase-dependent brightness motivate these cues but are not requirements for a complete particle-scattering model. See [NASA on ring shadows](https://science.nasa.gov/photojournal/rings-and-shadows/), [NASA on shadows across the rings](https://science.nasa.gov/resource/shadows-everywhere/), [NASA on ringshine](https://science.nasa.gov/photojournal/light-and-dark-tricks/), [Cassini observations of ring opposition brightness](https://www.sciencedirect.com/science/article/pii/S0019103513003849), and [NASA's overview of Saturn's rings](https://science.nasa.gov/mission/cassini/science/rings/).

## 6. Shared controls and inspection

Expose ring generation settings through the existing typed generation configuration and regeneration action. Do not add ring-only UI or script paths that bypass normal validation. A forced-host selector used by the default startup showcase must also pass through this generation configuration path.

Extend read-only game.inspect output to include:

- Host ID and ring presence/absence outcome.
- Ring seed/profile/generator version and whether occurrence was sampled or forced.
- Inner/outer physical radii, radial optical-depth/band/gap parameters, material family and composition-related controls.
- Seeded grain-scale/facet parameters and any screen-space filtering controls useful for visual debugging.
- Current presentation LOD/transition weight, close-patch blend, estimated particle pixel size, nearest-patch distance and display-scale mapping when useful for visual debugging.
- Camera/ring-plane incidence, irradiance-weighted star/ring-plane incidence, active shadow-source count and ringshine gain used by the current presentation.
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
- Implement filtered distant and intermediate radial detail from the same seed/profile. Add seeded ring-local close impostors around the camera-near patch whenever camera distance and projected particle size enter their fade ranges, regardless of selected body; preserve the smooth annulus everywhere else.
- Blend local particle coverage and optical depth to the annulus using projected particle size and camera-to-ring distance. Keep sites stable through simulation time and camera motion; tune the activation and fade ranges with release captures.
- Integrate ring orientation and radial scale with the host spin pole, current body display radius and every scale mode.
- Keep generated orbital rates and phase available for later particle presentation; radial bands, clumps and gaps shown in the system view stay static in ring-local coordinates.

**Step B review gate:** Ring bands and bounds remain aligned with the host across scale modes; distant and intermediate views transition smoothly without popping, crawling or hatching. A camera-near view shows an irregular, seeded particle patch near the camera and a smooth annulus farther away, whether the host, one of its moons or no body is selected; zooming out restores the annulus without a visible seam. At this stage, particle sites remain static; Step D adds the separately reviewed motion pass.

**Early implementation snapshot (2026-12-05):** The Bevy material uses one shared 512-segment flat annulus only as raster coverage; a ring-specific WESL shader supplies the seeded bands, optical depth, gaps, clumps and particle-like flecks. The first close flecks were shader cells with ring-local virtual normals, not meshes or thickened geometry. At that stage, the renderer multiplied generated grain scale by 3.0 and applied a minimum diffuse fill of 0.08 after PBR lighting. The current close impostor scale is tuned separately and documented in the later review entry; neither value is a physical particle measurement or albedo.

**Shader visual-review pass (2026-12-05):** The first owner capture read as a textured geometric band, with weak radial structure and no visible breakup into particles. The shader now combines filtered broad optical-depth zones, seeded narrow ringlets, sheared mid-scale streaks and clumping, and irregular polygonal shader flecks with virtual normals. The close LOD fades the continuous annulus into the shader flecks; no particle meshes or geometric thickness were added. In the release seed-42 capture at an 87 px projected radial width, the annulus shows clearer radial structure and the owner reports a substantial improvement. Close particle appearance remains provisional: current navigation frames the host rather than a ring sector, so the high-zoom view is deferred until a minor-object close-up can frame the ring interior. The default generated inner edge is 1.06 host radii and its radial extent is 1.31 host radii; the inner-edge distribution remains open for owner direction because it reads too close to the planet. Step B is not complete.

**Pseudo-gap particle-density correction (2026-12-05):** The outer-planet review capture showed jagged flecks inside narrow shader-generated ringlets. Close-fleck occupancy and opacity now follow the filtered radial density, including ringlet and authored-gap masks, so both the count and brightness of flecks taper in low-density lanes. `cargo check` and release shader loading passed. A usable visual recheck remains pending: RPC captures from the latest run were black both at the focused outer planet and under temporary neutral debug fill, so they could not verify this visual correction.

**Fixed radial gaps under orbital motion (2026-12-05):** Owner review observed that the pseudo-gaps appeared to wander as simulation time advanced. The time-varying Keplerian clump field had been multiplying optical depth and thereby moving the apparent gap profile. Radial optical depth is now derived only from the seeded, static band and gap masks. Time-varying clumps affect shading and shader-particle placement only where the static radial profile is dense; the close-LOD transition retains the static smooth profile in sparse lanes. Release shader loading and `cargo check` passed. A paired-time visual capture remains pending, so the visual behavior still needs owner review.

**Moving-artifact follow-up (2026-12-06):** The owner still observed apparent gaps moving after the prior separation passes. The phase-shifted angle had remained in the clump/streak coordinates, so those detail patterns still moved with sandbox time. Clump and streak fields now use static ring-local coordinates; the annulus color, optical depth, and particle fill mask are static; and time-varying per-cell dropout is removed. Phase samples affect only the particle coordinate/appearance field. The phase-quality uniforms had been zeroed in that earlier pass; the phase-alias correction below restores them only for safely fading particle motion.

**Phase-table alias correction (2026-12-06):** Read-only inspection of the default seed-42 outer giant at 2,992,114.83 simulated seconds (86,400x time scale) found a ring span of 28.10–57.54 million meters and host mass 1.05181e26 kg. With 32 radial phase samples, adjacent samples should differ by 81.87 radians; wrapped shortest-arc interpolation reduces that to 0.19 radians, discarding 13 turns. The CPU phase-quality calculation correctly returns zero above its 3.1-radian limit, but the prior presentation code sent zero diagnostics unconditionally, so the shader still used aliased phases for the grain coordinates. The renderer now passes phase quality, screen visibility and epoch phase; the shader circularly blends dynamic phase toward epoch phase as samples become unsafe. Static radial bands/gaps are unchanged. `cargo fmt --all --check`, `cargo check --features dev-control --locked`, and release shader loading passed. A paired-time visual confirmation remains open.

### Step C — Shadows, visual review and follow-up

- Add an analytic host-planet shadow mask to the disk and an analytic disk shadow mask to the host. Both use the shared static seeded radial density/gap profile and support every generated stellar source.
- Review grazing-angle opacity, edge-on raster coverage, transparent front/behind planet occlusion, and transitions between distant and intermediate ring detail.
- Add profile-driven ringshine to the host's night side, attenuated by ring optical depth and stellar incidence; keep it weaker than direct lighting.
- Keep every major moon outside the complete ring annulus, including authored gaps. Defer moon shadows and wakes until after differential particle motion and minor-body/ring interaction design.
- Capture fixed-seed overview, intermediate, closest-supported smooth-ring, edge-on, backlit, host-shadow-on-disk and disk-shadow-on-host views.

**Review gate:** The ring reads as a thin, translucent patterned annulus from representative angles and supported scales. Shadows move with system geometry while the radial gaps remain fixed; ringshine adds a restrained night-side cue; front/behind occlusion and LOD transitions are visually coherent. Inspection exposes the current view incidence, stellar incidence, shadow source count, ringshine input and LOD alongside the generated profile.

**Step C implementation and visual review (2026-12-06):** The ring disk and host surface now share a WESL radial-profile helper for broad bands, ringlets and authored gaps. For each generated stellar source, the ring shader tests whether the host blocks the star with a finite-angular-size penumbra; the host shader intersects each star ray with the tilted ring plane and attenuates the already-lit host output by the sampled ring optical depth and gap density. Both paths use the generated star set and update from current system geometry. Ringshine adds a bounded, profile-colored night-side fill weighted by ring optical depth, stellar incidence and the host's equatorial region; it is modulated by the host's per-pixel mapped color to preserve visible surface structure. These are analytic presentation approximations: both shadow masks scale the already-lit RGB, including ambient contribution, with a 0.25 host transmission floor and a 0.04 ring floor. Neither path models volumetric transport or multiple scattering. The material and ring-profile data remain authoritative; moon shadows and moon/ring overlap were not changed.

Release captures of the seed-42 startup system cover face-on, edge-on and backlit views (`captures/ring-stepc-faceon-wide.png`, `captures/ring-stepc-edge-on.png`, and `captures/ring-stepc-backlit.png`). The face-on capture shows the lit ring and a narrow ring-plane shadow on the host; the edge-on view confirms the thin carrier, front/behind planet depth behavior and the host shadow crossing the disk. Its pointed far edge is the annulus silhouette at a measured view-plane cosine of 0.017, where the flat disk projects to only a few pixels of radial width, not a drifting gap or a mesh spur. The backlit view keeps the annulus smooth without reintroducing hatching. `game.inspect` reports ring-plane view cosine, irradiance-weighted stellar incidence, active shadow-source count and ringshine gain. The shader loaded in release without WESL errors, `cargo fmt --all --check` and `cargo check --features dev-control --locked` pass. No tests or GPU performance measurements were run; system-view performance is not an acceptance gate under the owner's direction. Fixed captures review representative poses, but do not claim a temporal shadow-motion comparison.

**Ringshine detail and shadow-depth follow-up (2026-12-06):** Owner review found that a uniform additive ring-color fill flattened the gas-giant night side and that the host shadow remained too bright on the ring. Ringshine now multiplies the host's per-pixel linear mapped color, preserving its cloud bands and storm contrast; its base gain is raised to compensate for the surface-reflectance response. The ring's host-shadow floor is reduced from 0.18 to 0.012. Matched release captures at simulation time 0 and a 2.493-unit focused camera distance (`captures/ring-tune-lit-v4.png` and `captures/ring-tune-night-v4.png`) show unchanged detail on the lit hemisphere, discernible gas structure on the night side, and a much darker near-side ring shadow. The release shader loads cleanly. The ambient contribution and ring shadow remain bounded artistic approximations rather than a scattering model.

**Directional ringshine and screen-filtered host-shadow follow-up (2026-12-06):** The first surface-area quadrature missed the equatorial ring arc because its flat-disk exit cosine is zero at the horizon, and its strict test discarded those samples before the unresolved-particle scatter floor could contribute. The shader now aligns its 16 azimuth samples with the host surface's ring-plane projection, samples three radial bands, and retains horizon samples with a bounded 0.12 particle-scatter floor. A complementary diffuse term uses ring-plane stellar incidence, optical depth, host-shadow visibility, surface latitude and starward/visible-sector overlap. That overlap is strongest at the terminator and falls toward the anti-stellar point, while the result remains multiplied by the host's mapped surface color. The terms approximate unresolved particle scattering; the disk remains geometrically flat. The CPU base ringshine gain is 8.0 to compensate for the sector integration and host albedo response.

For host shadows, the shader computes gap-covered screen footprints and averages transmission after converting optical depth to light transmission. When the narrowest authored gap projects below 2.5 pixels, a continuous LOD term expands the radial filter to at most 1.75 screen pixels; the filter returns to the pixel footprint for resolved close gaps. Stellar angular-size penumbra softness remains a separate lower bound. This blends unresolved gaps without turning their optical depth into a solid shadow.

Release captures of the seed-42 forced inner giant show the lit surface and resolved shadow at 2.493 camera units (`captures/ring-followup-shadow-close-final.png`), filtered shadow at 6.133 units (`captures/ring-followup-shadow-mid-final.png`), and the terminator and anti-stellar lighting gradient (`captures/ring-followup-terminator-v2-final.png`, `captures/ring-followup-night-v2-final.png`). The night hemisphere retains subtle gas detail near the terminator and darkens toward the far limb. Runtime shader loading produced no WESL errors. `cargo fmt --all --check`, `cargo check --features dev-control --locked`, and `git diff --check` pass. No tests or GPU performance measurements were run; system-view performance is not an acceptance gate under owner direction.

**Localized moon-view impostors (2026-12-06):** The close layer is eligible only when the selected body is a moon orbiting the ringed host. Each annulus fragment combines camera distance in host radii with projected clump size; the provisional fade ranges are 0.12–1.6 host radii and 0.55–1.35 px, respectively. Generated grain spacing is multiplied by a 0.75 presentation scale. Particle sites use a seed-rotated jittered Voronoi field, static through simulation time; camera-aligned foreshortening and virtual normals suggest clump volume without changing the flat carrier. `game.inspect` reports the nearest-patch blend, particle pixel estimate and camera-to-ring distance; `game.describe` names the layer's scope and units. In release captures, a focused moon at 1.12 display units shows an irregular near patch while the rest of the same ring stays smooth; at 4.74 units the close contribution is zero. The parent-planet view keeps the impostor layer disabled. Captures: `captures/ring-impostor-randomized-close.png`, `captures/ring-impostor-randomized-moon-far.png`, and `captures/ring-impostor-planet-view-smooth-lit.png`. The release shader loaded without WESL errors; `cargo fmt --all --check`, `cargo check --features dev-control --locked`, and `git diff --check` passed. No tests or performance measurements were run. These values are empirically chosen starting points and remain open to further visual tuning.

**Selection-independent camera-proximity follow-up (2026-12-06):** The moon-selection gate is removed. The existing per-fragment distance and projected-size fades now control the close impostor patch for any ring camera view. A far, unselected overview remains smooth (`captures/ring-camera-proximity-overview.png`); an oblique planet-focused release capture shows a granular near patch with the farther annulus smooth (`captures/ring-camera-proximity-planet-ring-patch.png`). `game.describe` now reports that selection does not gate the layer. The prior paragraph records the earlier moon-gated implementation, not current behavior.

**Initial camera-local analytic impostor implementation (2026-12-06):** The earlier Voronoi-fleck layer has been replaced by a bounded 9x9 tile mesh. Each tile contributes up to 192 seeded parent sites, and each accepted parent owns four independently jittered child sites. Tile and site IDs derive from the ring seed, so overlapping windows retain their positions as the camera moves. Camera-facing quads are intersected analytically with irregular ellipsoids in WESL; the fragment shader shades the hit normal, applies gap and host-shadow attenuation, and writes the ellipsoid hit depth. Parent and child weights crossfade between 2.2 and 3.6 projected pixels, with children half the parent radius. Camera proximity and projected size also fade the patch per site, independently of selection. The annulus fades only locally to a 16% optical-depth floor, so the far sectors remain smooth. `game.inspect` exposes parent/child weights, estimated sizes and bounded batch site counts, plus whether the batch is enabled; `game.describe` documents both the nearest-patch handoff and per-site fade ranges. Release captures `captures/ring-impostor-grazing.png` and `captures/ring-impostor-patch.png` show the local clumps over the smooth annulus, while `captures/ring-impostor-annulus.png` shows the transition at a wider framing. The shader loaded without WESL errors, and `cargo fmt --all --check`, `cargo check --features dev-control --locked`, and `git diff --check` passed. The captures confirm the layer and handoff render, but this first implementation still reads coarse at the closest camera angles; particle scale and visual density remain provisional. No tests or GPU performance measurements were run.

**Population, tilt continuity and eclipse review (2026-12-06):** The camera-local patch initially used 768 parent candidates per tile and twenty-four tightly clustered child particles per accepted parent, with children at 28% of the parent radius. The fixed seed-1225 startup patch reported about 348,000 sites but still read as sparse clusters. The current batch uses 1,024 parent candidates per tile and up to forty-eight children per accepted parent, scattered over about 1.4 candidate-cell widths at 36% parent radius; each child independently applies authored gap-density acceptance. Counts vary with tile and annulus intersection. In a 1280×720 release capture at seed 1225, `captures/ring-impostor-eclipse-density-final.png`, the patch reports 702,226 retained sites (14,688 parents and 687,538 children), 0.998 close blend, 58.68 px estimated particle diameter and 0.1266 display-unit patch distance. The camera/ring-plane cosine is 0.0176, confirming the particles remain visible at a near-grazing angle. Returning to overview releases the batch and inspection reports zero retained sites. The close shader retains seeded crater/deformation detail and analytic ellipsoid shading. The shared finite-star eclipse uses projected host/star disc overlap; the moon's former 8% direct-light floor and particles' 2.5% floor are removed. At exactly 58,523.914074 s with simulation paused, physical positions place `planet-0/moon-0` 5.018 host radii behind its parent and 0.363 host radii from the shadow axis. The moon radius is 0.074 host radii, the star disc projects to 0.088 host radii at the moon, and the umbra radius there is about 0.916 host radii. The whole moon is inside the umbra; the capture shows it fully dark. `game.inspect` clock time was verified unchanged at capture, avoiding the earlier drift from pausing after the clock had advanced. `cargo fmt --all --check`, `cargo check --features dev-control --locked`, `git diff --check` and release shader loading passed; no tests or GPU timings were run.

**Wake investigation is future work after differential particle motion.** A later owner-directed visual study may evaluate whether moon sizes/orbits warrant an analytic density perturbation. It should establish legibility, continuity through movement and LOD changes, and cost before a wake feature is committed. Pan's interaction with Saturn's Encke Gap is a reference example, not a required template. [NASA's Pan overview](https://science.nasa.gov/saturn/moons/pan/).

### Step D — Differential particle motion (owner-directed next target)

- Advect seeded close-detail particle sites around the host with local Keplerian angular speed derived from host mass and ring radius. Use absolute sandbox time and deterministic material coordinates.
- Preserve the generated radial optical-depth profile, broad bands and authored gaps in place; only azimuthal material coordinates move in the first pass.
- Review at ordinary and accelerated simulation rates. Verify visible coherent flow, faster inner motion and slower outer motion, repeatability after pause/rewind, and stable close-detail LOD with no cell popping or temporal aliasing.
- Do not add independent radial random-walk velocity. If an organic radial cue is still wanted after review, investigate a bounded, seeded, zero-mean oscillation tied to orbital phase as a separate presentation effect.

This step should be completed before minor-body interactions. It provides the baseline moving ring field that later gap and wake effects can perturb.

## 8. Verification and performance direction

Verify:

- Repeated generation with the same seed, settings and generator version reproduces occurrence results, profiles, physical values and resolved radial structure.
- Profile extents are finite, outside the host surface, and below the chosen conservative Hill stability bound; dense/sparse structures have the intended Roche-relative tendencies.
- Configured frequency matches seeded batch statistics without depending on generation order; forced startup selection resolves to the innermost gas giant.
- Ring plane orientation agrees with the host spin pole, including tilted hosts, and the pattern does not inherit prime-meridian rotation.
- Screen-space filtering and the distant/intermediate transition preserve a single seeded profile without popping, crawling, hatching or subpixel aliasing.
- A camera-near close view shows an irregular, seeded particle patch only near the camera, regardless of body selection; distant parts of the same ring remain smooth, and zooming out returns the patch to the annulus without a seam.
- The shared radial optical-depth/gap function produces matching annulus shading and analytic disk shadows; seeded gaps remain fixed while shadow geometry responds to stellar/system movement.
- Host-on-disk and disk-on-host shadows remain correctly aligned with the host spin pole and all contributing stars.
- Edge-on opacity, alpha-blended front/behind occlusion, and disk/planet overlap are visually coherent in fixed-seed captures.
- Ringshine follows profile color, optical depth, stellar incidence and the host's night side without overwhelming direct light.
- The ring remains registered with the host's displayed radii across all scale modes and uses correct near/far planet occlusion.
- The default release startup displays a ring on its innermost gas giant; game.inspect and normal generation controls expose the same result and provenance.

**System-view performance direction (owner, 2026-12-05).** The current system view has ample performance headroom, including on weaker systems. Do not make GPU profiling, optimization or texture baking an acceptance gate for ring work while that remains true. Keep shader work bounded as ordinary engineering practice; revisit measurement only if visible slowdown appears or later scene additions materially change the workload. This document makes no measured GPU-cost claim.

## 9. References

- [NASA's Cassini overview of Saturn's rings](https://science.nasa.gov/mission/cassini/science/rings/)
- [Rings and Shadows — NASA Photojournal](https://science.nasa.gov/photojournal/rings-and-shadows/)
- [Shadows Everywhere — NASA Science](https://science.nasa.gov/resource/shadows-everywhere/)
- [Light and Dark Tricks — NASA Photojournal](https://science.nasa.gov/photojournal/light-and-dark-tricks/)
- [The opposition effect in Saturn's main rings as seen by Cassini ISS](https://www.sciencedirect.com/science/article/pii/S0019103513003849)
- [Pan — NASA Science](https://science.nasa.gov/saturn/moons/pan/)
- [Pan clears the Encke Gap and creates wakes — NASA](https://science.nasa.gov/resource/revealing-pans-influence/)
- [Daphnis and its moon-cleared Keeler Gap — NASA](https://science.nasa.gov/resource/daphnis-up-close/)
- [Saturn ring radii, including the Encke and Keeler gaps — NASA Goddard](https://nssdc.gsfc.nasa.gov/planetary/factsheet/satringfact.html)
- [Saturn mass, equatorial radius and rotation period — NASA Goddard](https://nssdc.gsfc.nasa.gov/planetary/factsheet/saturnfact.html)
- [World generation](design/world-generation.md)
- [Rendering and navigation](design/rendering-and-navigation.md)
- [Technical architecture](design/technical-architecture.md)
- [Scene command and scenario API](command-control.md)
