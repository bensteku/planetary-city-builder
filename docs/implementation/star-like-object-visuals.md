# Star-like object visuals

**Status:** Step 4 profile implementation complete. Runtime and visual verification are pending. Ordinary O-M MK star appearance is accepted and documented in [stellar appearance](../design/stellar-appearance.md). This guide scopes the separate visual work for brown dwarfs and compact stellar remnants.

## Scope and visual targets

Initial targets are brown dwarfs, white dwarfs, neutron stars and black holes. Keep these object kinds distinct from the ordinary O–M MK classification. Preserve authoritative physical properties separately from any display-size or brightness mapping.

- **Brown dwarfs:** A cool, low-luminosity, self-luminous object whose visible presentation emphasizes a cloudy, banded atmosphere. Reuse planet-atmosphere techniques where they fit; do not assume the ordinary stellar corona and spot treatment applies.
- **White dwarfs:** A compact, hot object with a restrained photosphere and temperature-driven color. The presentation must explain how a physically compact radius remains selectable and legible at system scale.
- **Neutron stars:** A compact, hot remnant with an optional pulsar presentation: rotating magnetic-pole emission beams and surface hot spots. Define how beam motion relates to simulation time and the existing point-source cues.
- **Black holes:** A dark central silhouette with an accretion disk only when the represented system includes accreting material. Decide the intended level of gravitational lensing before implementation; disk geometry alone does not provide the characteristic light-bending appearance.

Brown-dwarf cloud behavior, pulsar beams and black-hole lensing are visually distinct enough to need dedicated presentation profiles. Share meshes, materials or shader utilities only where that keeps each object's behavior clear. An isolated black hole may have no luminous disk. Peculiar ordinary stars, such as Wolf–Rayet and carbon stars, are outside this initial four-kind scope and can be proposed separately.

## Agreed direction

- **Object kinds and system centers:** Keep `BodyKind::Star` for ordinary O–M stars and add distinct `BodyKind` variants for brown dwarfs, white dwarfs, neutron stars and black holes. All five kinds can serve as the central object for a planetary system and as a focus target. Ordinary MK classification remains specific to `BodyKind::Star`.
- **Development and later generation:** Use deterministic fixtures while developing these visuals. After the visuals are complete, include the new kinds in generation with weights chosen for aesthetics and gameplay; exact weights are deferred.
- **Science-informed physical sampling:** Draw per-kind physical inputs from seeded, reasonable distributions informed by observations. Preserve physical correlations: derive dependent properties from sampled drivers with suitable models where available, and use documented joint distributions where they are not. Exact priors and equations remain open for implementation-time refinement.
- **Physical versus presentation properties:** For brown dwarfs, white dwarfs and neutron stars, mass, radius and intrinsic luminosity are physical properties; effective temperature is derived from luminosity and radius. A black hole has no photosphere or intrinsic luminosity, and its physical radius represents the event horizon. Accretion is explicit; an accretion disk may provide emitted light when present.
- **Black-hole lensing:** Use a good-looking simplified optical approximation, with no full general-relativistic ray tracing. NASA's visualization is a reference for the recognizable optical cues; the exact effect will be developed iteratively during black-hole presentation work. See [NASA SVS's black-hole visualization](https://svs.gsfc.nasa.gov/14619/).

Pulsar prevalence and timing, disk parameters and lighting contribution, neutron-star color treatment, compact-object scale thresholds and the exact lensing treatment remain open for kind-specific visual iteration. Brown-dwarf and white-dwarf color mappings now have initial implementations documented below and remain subject to visual tuning.

### Step 3 scale direction

- In Adaptive and Presentation modes, show white dwarfs smaller than ordinary stars and neutron stars smaller still. Give both a readability floor; tune its exact size with fixtures.
- In Physical mode, allow a focused camera to move close enough to inspect the object's physical surface while leaving physical radii and orbital positions authoritative.
- Start white-dwarf and neutron-star resolved-to-point transitions from the ordinary-star screen-size handoff. Drive cue color and brightness from emitted light; tune exact thresholds with fixtures.
- Defer per-kind focus framing and selection feedback until the concrete visual effects are in place. In particular, neutron-star beams and other surrounding effects may make the object's effective screen footprint larger than its surface.

### Step 3 current fixture tuning

The implementation currently maps white-dwarf presentation radius as `0.34 + 0.025 ln(1 + radius / Earth radius)` and neutron-star presentation radius as `0.15 + 0.01 ln(1 + radius / 10 km)`, in system-scene display units. Physical mode continues to map the authoritative physical radius and uses `1e-12` display units as the lower bound for focused camera distance and near clipping distance. White dwarfs and neutron stars reuse the ordinary-star 0.5–1.5 px resolved-to-point fade and 1 px cue; cue color comes from effective temperature and cue brightness from emitted luminosity. These are fixture-tuning values for visual iteration, not accepted final thresholds.

### Step 4 brown-dwarf and white-dwarf profiles

- Brown dwarfs reuse the gas-giant cloud shader and its seeded bands, jets, storm flow and simulation-time motion. Their presentation remains self-luminous: the spectrum lookup supplies chromaticity, while a separate render-space emission mapping and the existing point-source cue use intrinsic/emitted luminosity.
- Brown-dwarf color uses published CIE 1931 RGB samples calculated from the ATMO 2020 atmosphere spectra at solar metallicity and `log10(g [cm/s^2]) = 5`. Samples are interpolated in linear sRGB and clamped to 200–3000 K. The active fixture temperatures are currently 350–2500 K. This grid has one gravity and metallicity and does not model cloud-conditioned colors or horizontal patchiness. The spectrum sample anchors a stylized multi-tone palette: burgundy-plum mantle colors form the broad base, deeper violet accents mark some bands and storms, and muted burgundy tones distinguish the other belts. The spectrum-to-color approach follows Cranmer's model-spectrum comparison, while this cloud palette remains an aesthetic rendering approximation. See [Cranmer (2021)](https://iopscience.iop.org/article/10.3847/2515-5172/ac225c) and the [ATMO 2020 model grid](https://doi.org/10.1051/0004-6361/201937381).
- Cloud sedimentation efficiency (`f_sed`) is a seeded uniform draw over model-supported values 1, 2, 3, 4 and 8. The current temperature-conditioned support is 1–4 at 1400 K and above, 4 or 8 at 900 K and below, and all five values between those thresholds. Lower `f_sed` represents thicker clouds. Sonora Diamondback supplies plausible cloud-model values over overlapping brown-dwarf temperatures and gravities, but does not establish occurrence frequencies; these draws are development priors, not measured population weights. See [Sonora Diamondback](https://doi.org/10.3847/1538-4357/ad71d5).
- The cloud shader's initial seeded ranges are 6–10 bands, 0.14–0.36 band strength, 0.20–0.52 turbulence, one or two modest storms, 0.16–0.34 storm strength, 0.0015–0.0045 cloud relief, 300–500 m/s cloud wind, 0.08–0.24 dimensionless shear and 0.90–1.45 fine-turnover multiplier. The 300–500 m/s wind range follows reported brown-dwarf wind estimates; the other shader amplitudes and storm counts are visual proxies and need fixture review. See the [brown-dwarf wind review](https://doi.org/10.1007/s11214-020-00758-8).
- Brown-dwarf resolved-surface emission strength is currently `clamp(40 * sqrt(L / L_sun), 0.45, 0.80)` in dimensionless shader intensity. The 0.45 floor keeps cloud structure readable in the close-up mesh; it is an explicit render mapping, not a physical radiance equation, and does not change luminosity used for planetary illumination. At point-source scale, the established cue brightness still follows emitted luminosity and render-space distance attenuation.
- White dwarfs reuse the ordinary star photosphere shader, with a temperature-derived blackbody-inspired color, much lower surface relief, and no active regions. The shared color approximation clamps temperatures to 1667–25000 K, so the hottest fixture colors saturate at its current upper limit. White dwarfs do not spawn ordinary-star atmosphere, filament, chromosphere or corona layers. Their underlying body palette and point cue both follow current effective temperature.
- Brown-dwarf presentation radius currently maps to `0.70 + 0.02 ln(1 + radius / Jupiter radius)` system-scene display units, keeping the visible body below the ordinary-star scale. Brown dwarfs join the existing 0.5–1.5 px resolved-to-point fade and 1 px cue; cue color uses the same atmosphere lookup as the surface.
- These values are fixture-driven initial settings. Brown dwarfs and white dwarfs are not yet added to random system generation, and visual acceptance remains pending.

## Engineering constraints

- Keep ordinary `StellarClassification` labels for O–M stars. Add a separate, explicit object-kind contract for the new categories rather than forcing them into an approximate MK label.
- Keep physical radius, luminosity, temperature and spin separate from render-only radius, display brightness and emission effects. Compact objects need a deliberate resolved-object/point-cue transition across supported scale modes.
- Give each visual profile stable seeded parameters. Drive animation from simulation time and preserve deterministic inspection and fixture setup.
- Expose supported feature actions and state queries through the shared typed action/query contract and development API. Do not rely on script-only mutation or inspection paths.
- Integrate each kind with selection, camera focus, lighting, occultation, picking and overview presentation. A surface shader by itself is not a complete object presentation.

## Visual references

- [NASA overview of stellar types](https://science.nasa.gov/universe/stars/types/) — white-dwarf scale and color context.
- [NASA JPL brown-dwarf weather](https://www.jpl.nasa.gov/news/scientists-improve-brown-dwarf-weather-forecasts/) — changing cloud and band structure.
- [NASA Hubble overview of pulsars](https://science.nasa.gov/mission/hubble/science/science-behind-the-discoveries/hubble-pulsars/) — rotating neutron-star beams.
- [NASA black-hole anatomy](https://science.nasa.gov/universe/black-holes/anatomy/) — accretion disks, the dark shadow and gravitational lensing.

## Rough implementation guide

1. **Set visual scope and fidelity.** Choose the initial appearance for each kind, decide when a neutron star is shown as a pulsar, and settle whether black-hole lensing is a stylized screen-space effect or a more complete light-bending model. Define the accretion-disk state explicitly.
2. **Define presentation and inspection contracts.** Add the object-kind data and presentation inputs while keeping physical properties authoritative. Add deterministic fixture configurations and bounded inspection fields through existing shared interfaces.
3. **Solve compact-object scale behavior.** Specify physical, Adaptive and Presentation views, including minimum readable size, point-cue transitions, focus distance and selection feedback for white dwarfs and neutron stars.
4. **Implement brown-dwarf and white-dwarf profiles.** Reuse the ordinary star or planetary atmosphere pipeline where appropriate, then review their color, structure, lighting and size from overview through close view.
5. **Implement neutron-star presentation.** Add compact surface cues and seeded pole/beaming structure. Verify rotation and pulse timing under pause, time seek and ordinary playback.
6. **Implement black-hole presentation.** Add the dark silhouette and optional disk. Prototype the agreed lensing level against camera movement and background stars before expanding the effect.
7. **Integrate and inspect all kinds.** Validate lighting, occlusion, selection, picking, camera focus, resolved/point transitions and scene replacement for deterministic fixtures in every supported display mode.
8. **Record acceptance and limits.** Complete owner visual review, capture authorized evidence through `game.capture` when requested, document performance evidence and remaining approximations, and update this guide to the stable-state summary after acceptance.
