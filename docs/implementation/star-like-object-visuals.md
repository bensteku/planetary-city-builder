# Star-like object visuals

**Status:** Planned. Ordinary O–M MK star appearance is accepted and documented in [stellar appearance](../design/stellar-appearance.md). This guide scopes the separate visual work for brown dwarfs and compact stellar remnants.

## Scope and visual targets

Initial targets are brown dwarfs, white dwarfs, neutron stars and black holes. Keep these object kinds distinct from the ordinary O–M MK classification. Preserve authoritative physical properties separately from any display-size or brightness mapping.

- **Brown dwarfs:** A cool, low-luminosity, self-luminous object whose visible presentation emphasizes a cloudy, banded atmosphere. Reuse planet-atmosphere techniques where they fit; do not assume the ordinary stellar corona and spot treatment applies.
- **White dwarfs:** A compact, hot object with a restrained photosphere and temperature-driven color. The presentation must explain how a physically compact radius remains selectable and legible at system scale.
- **Neutron stars:** A compact, hot remnant with an optional pulsar presentation: rotating magnetic-pole emission beams and surface hot spots. Define how beam motion relates to simulation time and the existing point-source cues.
- **Black holes:** A dark central silhouette with an accretion disk only when the represented system includes accreting material. Decide the intended level of gravitational lensing before implementation; disk geometry alone does not provide the characteristic light-bending appearance.

Brown-dwarf cloud behavior, pulsar beams and black-hole lensing are visually distinct enough to need dedicated presentation profiles. Share meshes, materials or shader utilities only where that keeps each object's behavior clear. An isolated black hole may have no luminous disk. Peculiar ordinary stars, such as Wolf–Rayet and carbon stars, are outside this initial four-kind scope and can be proposed separately.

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
