# Visual star design

**Status:** The owner has accepted the current generated-star appearance. Its existing photosphere, magnetic activity and atmosphere effects now receive deterministic per-star parameterization from mass, radius, luminosity-derived temperature and spin. Expanded evolutionary classes remain outside this current profile.

This document records the star-rendering discussion and a broad implementation path. It covers the star’s visible surface and surrounding activity, plus the related population and multiple-star goals discussed alongside it. The renderer is presentation; it does not simulate stellar plasma or create gameplay effects.

## 1. Agreed design

### 1.1 Visual target

**DECIDED.** A close star should read as a living, turbulent object. Its visible surface continually boils and changes, and its atmosphere can extend beyond the photospheric disk through corona, prominences, loops and occasional eruptions. Animated color patterns on a perfectly smooth sphere alone do not meet this target.

The overall stellar body remains legible as a star. Broad surface motion, irregular limb activity and a few clear off-limb structures provide depth and energy. The exact amount of silhouette disruption is an art-tuning choice for the prototype.

Gas giants retain their own appearance goals. Their calmer-looking sphere presentation does not set the visual target for stars.

### 1.2 Rendering and gameplay boundary

**DECIDED.** Stars use a dedicated rendering path and star-specific shaders, materials, parameters and visual layers. The rocky-planet and gas-giant appearance shaders are separate systems. Their appearance code and feature models are not reused for star rendering.

Granulation, spots, flares, loops, corona and related motion are decorative. They do not model stellar weather, alter orbits, change gameplay state or modulate a planet’s illumination based on individual visible events. The authoritative star record determines its position, luminosity and other physical properties. Those properties determine where scene lighting originates and its physical color and intensity. The rendered surface is not the source of truth for lighting.

Geometric occultations are a separate visibility calculation. Another star may temporarily block some of a source star’s apparent disk from a camera or a receiving body. This changes the visible or received flux for that viewpoint, while the source star’s authoritative luminosity and emitted color remain unchanged.

The star’s visible RGB appearance and the light delivered to other scene objects may need separate display treatments. Exposure, tone mapping and deliberate emissive presentation must not silently change the authoritative luminosity or spectrum.

### 1.3 First prototype

**PROVISIONAL.** Begin with a Sun-like star based on the visible photosphere and high-resolution granulation references. The prototype should show moving convection, limb shading, a few dark active regions and a corona with visible structures beyond the limb. Keep the disk recognizable while making its activity unmistakable.

There is no urgent art decision blocking the prototype. Start with moderate silhouette disruption and tune it after review. Exact loop density, prominence size, animation speed, palette grading and amount of flare activity remain open.

## 2. Current repository context

The authoritative star model already records mass, radius, luminosity and spin. M1.4 added single, binary and hierarchical triple-star systems, barycentric orbital frames, and mass-based default radius and luminosity relationships. Generation profiles and overrides already bias distributions; see [M1.4](../milestones/M1.4.md) and [world generation](../design/world-generation.md).

Stars use a dedicated photosphere shader, an independent atmosphere shader and a separate point light. Granulation, active regions, prominence strands, jets, filaments, coronal holes and streamer fans share seeded star-local activity state. The point light derives its color from the temperature mapping and its intensity from authoritative luminosity. See [star_surface.wesl](../../assets/shaders/star_surface.wesl), [star_atmosphere.wesl](../../assets/shaders/star_atmosphere.wesl), [star.rs](../../src/presentation/scene/appearance/star.rs) and [setup.rs](../../src/presentation/scene/setup.rs).

The physical record still has no explicit effective temperature or spectral/evolutionary classification. The presentation derives effective temperature from luminosity and radius using the Stefan-Boltzmann relation, T_eff = (L / (4πR²σ_SB))^(1/4), then maps it to a blackbody-inspired display color. A data-backed temperature/class can replace this derivation if the generation model later adds one.

The planetary surface renderer is in [solar_mapped_material.wesl](../../assets/shaders/solar_mapped_material.wesl). It has gas-specific advection, multi-scale noise, domain warping and projected-footprint filtering. These are useful technique references. The star renderer remains a separate feature and visual model.

## 3. Image and shader references

References guide morphology and motion. They do not require copying code or treating every instrument color as visible-light color.

| Reference | Useful observation | Design use |
|---|---|---|
| [NASA SDO visible-light 4500 Å imagery](https://science.nasa.gov/svs/three-years-of-sdo-images/) | This wavelength shows the photosphere and sunspots in a visible-light view. | Full-disk palette, spots and limb appearance. |
| [NASA Hinode granulation sequence](https://svs.gsfc.nasa.gov/3412), including [frame 0060](https://svs.gsfc.nasa.gov/vis/a000000/a003400/a003412/HinodeGbandClose_stand.HRstills.0060.jpg) and [frame 0311](https://svs.gsfc.nasa.gov/vis/a000000/a003400/a003412/HinodeGbandClose_stand.HRstills.0311.jpg) | Close-up G-band images show dense, irregular granulation, with visible change between observations hours apart. | Cell shapes, bright centers, dark lanes and the surface’s continuous change. |
| [NASA SDO multi-wavelength imagery](https://science.nasa.gov/svs/three-years-of-sdo-images/) | EUV wavelengths reveal hotter coronal material and flares, while other bands reveal different solar layers. | Coronal structure and eruption references. Instrument palettes are wavelength-specific, not literal visible-light colors. |
| [Procedural star rendering tutorial](https://www.reddit.com/r/gamedev/comments/33xuyj/procedural_star_rendering/) | Builds from procedural granules and spots to a noise-shaped corona, then adds glow and lens effects. | Useful layer-by-layer precedent. The billboard corona and screen-space optics do not provide close-up 3D plasma by themselves. |
| [Exoplanets star surface vertex shader](https://github.com/guinetik/exoplanets/blob/master/public/shaders/v2/star/surface.vert), [surface fragment shader](https://github.com/guinetik/exoplanets/blob/master/public/shaders/v2/star/surface.frag), [corona shader](https://github.com/guinetik/exoplanets/blob/master/public/shaders/v2/star/corona.frag), and [flame-tongue shader](https://github.com/guinetik/exoplanets/blob/master/public/shaders/v2/star/flameTongues.frag) | Demonstrates vertex displacement, layered surface noise, separate outer layers and seed-driven prominence effects. The [scene setup](https://github.com/guinetik/exoplanets/blob/master/src/components/StarSystem/CelestialBody.tsx) combines spheres, billboards, rays and flare effects. | Strong visual prototype reference. Much of its corona and prominence appearance is still heuristic and view-dependent; use it as an artistic recipe, not as true volumetric structure or a stellar simulation. |
| [Gas-storm implementation guide](gas-storm-implementation.md) and [current gas shader](../../assets/shaders/solar_mapped_material.wesl) | The gas presentation has advected, multi-scale procedural fields, explicit phases, stable seeds and screen-footprint filtering. | Reapply the general ideas of convection-like flow and bounded animated noise in new star-specific equations. Do not carry over gas bands, jet lanes, storm shapes or palette logic. |

## 4. Star visual layers

### 4.1 Distance and detail

**DEFERRED.** The owner finds the current star presentation adequate from afar and has not seen a performance issue. Step 4 will not add a separate distant representation or a star-specific LOD transition. Revisit this only if visual review finds that distant stars become unreadable or measured performance makes the current treatment costly.

Keep authoritative per-star lighting independent of visible-surface changes. The rendered star must not replace, move, recolor or change the strength of its physical light source.

### 4.2 Photosphere

The visible surface should combine structures with different sizes and lifetimes:

- Granulation: bright irregular cells separated by darker lanes, with rapid local evolution.
- Broad convection: slower, larger-scale rising and falling brightness and color.
- Active regions: slower persistent areas with stronger surface variation, potentially including dark spots and brighter surrounding regions.
- Fine boiling detail: filtered high-frequency motion that remains readable at close range and does not shimmer at distance.

Use body-local, seam-free coordinates and seeded variation. Advected and warped multi-scale fields can borrow the gas shader’s numerical approach, while star-specific flow patterns define the appearance. Avoid making all motion a rigid rotation of one noise texture.

### 4.3 Surface relief and limb

Use broad, bounded displacement to make the limb and surface feel unsettled. Keep fine granulation in shading rather than displacing every fine detail geometrically. Relief should be appropriate to the available mesh detail and close-up level.

Use limb darkening and HDR-aware brightness so the photosphere remains spherical in overall form while showing detail. Avoid clipping the surface to flat white at the exposure needed for the corona. The visible color grade can be art-directed within the temperature-derived palette.

### 4.4 Corona, loops and eruptions

Corona should extend beyond the photospheric edge and change over time. A uniform transparent halo is insufficient at close range.

**PROVISIONAL.** Prototype a layered atmosphere around the surface, then add a small number of readable prominence or loop structures. Candidate approaches include emissive ribbon or tube geometry and a procedural shell or volume. Loops can be seeded, anchored near active surface regions and animated with changing brightness and shape. A few coherent structures should provide stronger depth cues than a dense radial noise field.

Coronal motion, loops and flares are visual effects. They do not need magnetic-field simulation. Camera movement should reveal their spatial placement through parallax and natural occlusion by the photosphere. Screen-space glow and rays may support the distant presentation, with restrained use in close-up views.

### 4.5 Stellar color and light

**DECIDED.** Visual color should follow stellar physical properties rather than assigning every star the same orange skin. Effective temperature or a stellar class should provide the basis for the photosphere palette. Radius and luminosity remain distinct physical quantities; luminosity controls light output rather than being replaced by shader brightness.

**PROVISIONAL.** Compute an initial effective temperature from the stored luminosity and radius when no catalog or generated temperature is available. Use a blackbody-inspired mapping as a starting palette, then tune the rendered surface through exposure and color grading. Distinguish the display palette from the engine’s physically meaningful light color.

## 5. Stable visual parameters

Visual variation should remain reproducible while animation continues:

- Derive a stable appearance seed from the system seed and stable star ID, isolated from unrelated physical generation draws.
- Keep each star’s base palette, surface pattern, active regions and prominence layout stable for the same generation inputs.
- Animate from explicit time/phase inputs and wrap large phase values before narrowing them for GPU use.
- Use a star-local coordinate frame aligned with its spin orientation where rotation is part of the presentation.
- Keep all visual parameters bounded and inspectable. Avoid hidden frame-history dependence for features that should reproduce after a pause or time seek.

Decorative plasma advances from sandbox time, so pause and time-seek reproduce the same star state.

### Property-derived appearance profile

The current profile is a deterministic presentation heuristic, not a stellar-structure solver. It uses solar-normalized mass and radius, derived effective temperature and absolute spin rate. Conversion to solar units happens before dimensionless ratios are formed; the resulting scales only tune display features.

- Outer-convection activity is `1.0` through 6,200 K, then smoothly fades to `0.12` by 8,500 K. This reduces solar-style magnetic effects for hotter generated stars.
- Rotation response is `sqrt(25 days / spin period)`, bounded to `0.55–1.65`. Multiplying it by the convection weight and a stable `0.82–1.18` per-star draw gives magnetic activity in `0.06–1.75`.
- Granulation scale follows `(T_eff / 5772 K) * (R / R_sun) / (M / M_sun)`, with a `0.60–1.70` physical-property range and `0.92–1.08` seeded variation. It changes procedural cell frequency and active-region size; it does not change physical radius.
- Granulation contrast stays near the accepted baseline, with a temperature/rotation response and `0.92–1.08` seeded variation. Spot coverage gets an independent `0.75–1.25` multiplier.
- Event rate follows the square root of magnetic activity, with `0.85–1.15` seeded variation and a `0.22–1.80` bound. It changes active-region turnover, eruption chance, jet recurrence, coronal-feature recurrence and texture speed.
- Feature capacities remain fixed at the existing mesh limits. Activity and event-rate weights vary how many sites and strands are visibly active, without allocating per-star geometry at runtime.

`game.inspect` returns the profile version, rotation period and all derived multipliers under each star's `star_presentation.visual_profile`. Seeded draws use a star-specific profile salt and do not consume physical-generation randomness. Decorative changes continue to evaluate from sandbox time.

## 6. Stellar population and multiple systems

These goals are part of the wider star design, separate from the first surface-shader prototype.

**DECIDED.** General generation should support a varied, scientifically informed population rather than only main-sequence stars. The Sun-like development fixture remains Sun-like. For ordinary generated systems, use data-informed distributions and correlated properties such as mass, radius, luminosity, temperature/color and stellar sequence or evolutionary class.

Users should be able to bias generation parameters independently or through blendable profiles. Examples include increasing the share of Sun-like stars and changing the frequency of binary or ternary systems. These weights are generation preferences; they should blend the underlying distributions rather than averaging finished systems. Preserve deterministic generation and provenance as required by [world-generation design](../design/world-generation.md).

The optional Cinematic highlight setting is a separate composition-level guarantee: it can surface a stable close-pair binary or hierarchical triple without changing the ordinary stellar population or these profile weights. See [cinematic generation and highlight systems](../design/world-generation.md#53-cinematic-generation-and-highlight-systems).

Single stars, binaries and hierarchical triples are already represented in the physical model. Each visible star should render as an independently seeded component at its analytic position, and each contributes scene lighting from its own physical properties. A combined glow may be a presentation effect, but it does not merge their authoritative identities or light sources.

Black holes and neutron stars are **DEFERRED** until ordinary star generation and system presentation are established. They may become weighted center-object choices in a later generation model. Their accretion disks, jets, lensing or other presentation require separate design; this document does not specify those renderers.

## 7. Broad implementation guide

The order below isolates the appearance work from the active planet, moon and ring systems.

### Step 0 — Establish the baseline

1. Record the current star rendering, authoritative star data and per-star light behavior.
2. Select a Sun-like fixture and a multi-star fixture. Preserve the existing Sun-like hardcoded development scenario.
3. Keep the visual reference images and viewport/camera positions fixed for before-and-after review.
4. Confirm the star work remains in its own rendering module/material and does not alter planet or ring appearance code.

### Step 1 — Define the star render contract

1. Add a dedicated star presentation input containing only the physical values and seeded visual parameters needed by the renderer.
2. Determine how effective temperature or spectral/evolutionary class is supplied or derived. Record units and fallback behavior.
3. Keep the physical light source derived from authoritative star position, color/spectrum and luminosity. Separate it from the visible surface’s exposure and emissive treatment.
4. Make generated or user-adjustable star parameters use the shared typed action/query contract and development inspection interface when they are feature-level settings.

### Step 2 — Build the close photosphere

1. Establish a dedicated star surface material and body-local procedural coordinate system.
2. Implement broad convection, medium cells, fast granulation and temperature-based color.
3. Add seeded spots and active regions with lifetimes distinct from the fast convection detail.
4. Add limb treatment and bounded broad displacement. Keep fine details in filtered shading.
5. Review the surface first without corona, lens glow or extra flare layers so its motion and color can be judged independently.

Surface-spot shape note: Avoid concentric radial masks. Build spots as clustered, displaced umbral cores with broken, filament-rich penumbrae, using seeded spatial noise and advected perturbations.

### Step 3 — Make the star read as a 3D active object

1. Define a seeded stellar-activity complex as the unit of presentation, instead of treating each visible loop as an unrelated object. A complex has paired surface footpoint groups plus stable parameters for orientation, extent, activity, morphology and internal variation. Derive these from the star’s appearance seed and keep the description independent of unrelated physical-generation draws. Associate the complex with the same active surface region used by the photosphere, without simulating or storing a magnetic field. Start with one clear complex on the existing default-system star; add more only after one reads clearly.
2. Keep the visible phenomena distinct while allowing them to share a complex. A loop arcade is a related bundle of hot, closed structures near an active region. A prominence or filament is denser and cooler; it should read differently against the bright photosphere and beyond the limb. An outburst is a lifecycle in which a coherent structure builds, launches, expands, then partly returns, breaks apart or fades, rather than a loop that simply grows taller. A jet should read as a narrower, more directed outflow with a visible basal source. Use the NASA/SDO and Hinode references in §3, including the [paired prominence and filament views](https://science.nasa.gov/earth/earth-observatory/solar-prominence-40771/) and [SDO eruption sequence](https://science.nasa.gov/earth/earth-observatory/prominence-from-the-solar-dynamics-observatory-43717/), to guide shape and timing. Instrument wavelength colors are reference imagery, not a required visible-light palette.
3. Keep the render representation open. Drive candidate renderers from the same activity description, then compare the current mesh-based strand approach with varied tapered strands or ribbons inside a softer procedural density or volume treatment. A hybrid is also possible. Treat mesh topology as a scaffold if needed; shader-defined material, irregular edges and internal flow must make the visible structure read as plasma rather than smooth wire. Compare the candidates for silhouette, depth, camera parallax, disk crossing, overlap behavior and rendering cost before selecting one.
4. Build organic variation into both outline and interior. Use seeded asymmetry, nested strands or curtains, changing width and density, uneven brightness, partial breaks and merging, and motion that follows each structure. Add a turbulent basal region so plasma emerges through a visibly active surface area; have the same activity strengthen or alter the surface footpoint appearance. Avoid repeated smooth arches with uniform cross-sections, identical additive glow and independent bobbing. The visible plasma should read as material, not as a bright outline of an invisible field line.
5. Animate on multiple time scales from explicit time and stable seeds. Short-term motion should use smooth, band-limited, zero-mean seeded noise sampled from nonrepeating temporal knots for irregular wobble and boundary motion. Mid- and long-term motion should meaningfully change the complex through slow footpoint drift, structural expansion or contraction, changing activity and lifecycle events. Let site lifetimes vary around a mean, and seed event occurrence, amplitude, timing and duration per site so every complex does not erupt at the same life stage. Do not use fresh per-frame random values, unbounded random walks or phase jumps. Derive motion analytically from the selected animation clock and preserve deterministic pause and time-seek behavior. Use sandbox time for the prototype unless later review identifies a need for a separately controllable visual clock.
6. Make the effect spatially convincing from multiple views. Preserve parallax and photosphere occlusion. Dense material should emit beyond the limb and reduce or absorb contrast when crossing the bright disk; a uniformly additive treatment is insufficient. Let strands emerge through or be partially occluded by the turbulent basal region rather than ending as clean attachments on the surface.
7. Prepare repeatable visual states on the existing default-system star. Fixed debug structures and lifecycle timings may be added temporarily to make quiet, active and outburst states easy to inspect; they must use the shared typed action/query contract when exposed as feature-level controls or state. Review full-disk, disk-crossing and limb views while moving the camera, including the outburst at several points in its lifecycle and at least one alternate appearance seed. Reject a result that reads as attached tubes, works only from one angle, loses its surface connection, flickers, or changes discontinuously over time. Do not add more complexes until one passes this review.

Prototype timing note: the loop-linked surface group and seven additional independent spot/plage groups share seeded multi-week sandbox-time schedules at a 1x time multiplier. `game.inspect` reports each multiplier and effective site duration.

Active-region prototype status: the eight seeded sites are broad magnetic activity regions, not eight guaranteed sunspot groups. Each site has a seeded 20–36 day mean period and phase; each replacement gets a seeded 40–60% active window with smooth birth and fade. At the current simulation time, the star can have zero to eight active regions. Loops remain associated with these regions, and the three larger jet events use sites 0, 3 and 6 with their own event timing. A deterministic per-region weight lets only a subset of active regions develop dark sunspot groups; plage and the low-contrast chromospheric network can remain visible without a dark spot. Granulation and broad surface texture cover the full globe.

Cool filament prototype status: four irregular, low-arching strands use alternating active sites 0, 2, 4 and 6, but their centers sit near the active-region boundaries instead of directly over the spot centers. Their blended shader softens the disk-crossing contrast and limb transition, with noisy density and low off-limb emission. `game.inspect` reports each strand's site, activity, active flag, progress and duration. This remains a presentation approximation; filaments can also occur in quiet-Sun magnetic regions that have no visible sunspots.

Large-scale corona prototype status: up to two independently seeded, irregular coronal-hole masks reduce only the low-contrast chromosphere emission; they do not darken the photosphere. Up to three broad streamer fans use separate roots and slow lifecycles, with tapered noisy sheets, faint emission over the disk and stronger visibility beyond the limb. Hole and fan schedules span multiple months of sandbox time. This is a visual approximation of large-scale coronal density structure; it does not simulate open magnetic fields or solar-wind transport. `game.inspect` reports capacities, current active counts, local centers, dimensions and lifecycle progress.

### Step 4 — Present multi-star systems

1. Build repeatable binary and hierarchical-triple fixtures with the existing star-count generation settings. Review them beside the Sun-like single-star fixture.
2. Render each component at its analytic position with its own stable ID, appearance seed, physical properties, visual profile and light contribution.
3. Review orbital motion, component separation, overlap and illumination from both system overview and focused-star views. Structural barycenters remain invisible; they are not substitute star objects.
4. In Adaptive mode, close stellar components share one radius-scale blend evaluated at their shared barycenter. Couple a pair when its orbital apastron stays inside the innermost major planet's periapsis; this lets a close tertiary join the inner pair while a companion at planetary distances scales independently. If no planet orbit is present, only direct pair members share a blend.
5. Keep the existing star representation at all current viewing ranges. A new star-specific LOD is deferred unless visual or performance evidence warrants it.

### Step 5 — Expand visual profiles

1. Keep the Sun-like appearance as the first approved reference.
2. Map additional supported stellar classes to temperature-derived palettes and tuned surface/corona parameter ranges.
3. Add visual differences only when supported by data or clearly identified as art direction; avoid assigning all stars the same activity level and scale.
4. Keep appearance draws isolated so adding a shader variation does not perturb physical generation.

### Step 6 — Review and tune

1. Review full-disk, intermediate and close-up views for a Sun-like star, then add cooler and hotter examples.
2. Review single, binary and hierarchical triple systems with their actual positions and light contributions.
3. Check surface readability, silhouette motion, loop depth, component occlusion, color and exposure.
4. Profile representative release workloads at close range and system overview if the layered shader or geometry causes a noticeable cost. Record hardware, settings, star count and view distance.
5. Record the accepted appearance, unresolved limitations and owner visual feedback in the applicable milestone notes.

## 8. Acceptance criteria

A first accepted star renderer should satisfy these visual and engineering checks:

- Close views show continuously changing convection and coherent structures rather than a static ball with a rotating texture.
- Surface detail stays readable without destroying the photosphere’s overall shape or clipping to white.
- Corona and several prominences visibly extend beyond the limb and retain spatial placement as the camera moves.
- Different seeds produce distinct but stable appearance layouts; the same seed and star ID reproduce them.
- Temperature or class changes produce a meaningful palette and profile change.
- A star’s surface presentation effects never alter its physical record, orbit, gameplay state or intrinsic emitted light. Geometric occultation may attenuate the flux received by a camera or body according to physical positions and radii.
- Every star in a multiple system retains its own physical light source and visual identity.
- Binary and hierarchical-triple components remain independently identifiable as their orbits progress, with each light source following its own star.

## 9. Open decisions

These decisions can be settled during the prototype; none blocks the initial Sun-like surface pass:

- How much the stellar limb should break under ordinary activity, and how rare large eruptions should be.
- Whether prominence loops use ribbon/tube geometry, a procedural shell, a volume, or a combination.
- The animation clock’s pause and time-seek behavior.
- The final temperature-to-display palette, exposure treatment and visual class profiles.
- The evidence that would justify a later star-specific LOD or performance pass.
- The scientific catalogs, population distributions and user-facing weighting controls for later generation work.
