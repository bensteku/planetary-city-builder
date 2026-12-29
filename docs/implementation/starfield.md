# Global systems, starfield and interstellar view

## M1 baseline

The system view renders a deterministic synthetic background population, Sol, a diffuse Milky Way, selected galaxy and nebula fixtures, star-cluster points and foreground dust masks. The point population is fitted from aggregate Gaia observations for visual variety; it is not a complete stellar census. Fixture records remain separate from synthetic-star identities. Background sources are visual data and cannot be selected as generated systems or travel targets.

The startup profile uses a spherical playable region with a 10 pc radius, a 5 pc background gap, a 15 pc–100,000 pc source-distance envelope and 148,000 generated candidates. These are accepted provisional defaults for later playtesting, not world limits. The field is currently generated at application startup and the active-system observer uses a prototype origin. The implemented baseline and caveats are summarized in the [M1 final report](../milestones/M1-final.md).

## M2 ownership and localization

The global state is the primary owner of generated systems. Each system entry has a stable domain identity and carries its position and orientation in the shared global/interstellar game-space frame. Its internal celestial positions and orbital hierarchy remain in the system-local physical frame. Converting between the two frames must be explicit and must not rewrite a generated system's local physical records.

Global generation owns the system collection and the global starfield data. System records are generated from stable identity and independent seed domains so adding or generating an unrelated system does not reshuffle existing systems or the background population. The global owner supplies each system's localization to the starfield view; the single-system prototype's zero-origin observer is not the M2 data model.

When viewing one system, other generated systems can use the shared point-source presentation path, with stable identity kept alongside visual data. A system marker is distinct from synthetic stars and fixtures and is the only one of those source types eligible for system selection and navigation. Its apparent cue derives from the generated system's visible emission sources; cue size and distance compression are presentation mappings, not global coordinates.

M2 adds interstellar selection and transition actions plus queries for global state, system identity, localization and current view. At wider zoom, a galaxy-scale view presents the Milky Way and selected fixtures. The existing diffuse Milky Way and galaxy meshes are background presentation in the system scene; they do not implement that navigable galaxy view or a transition to it. Camera transitions need not be physically continuous, but returning to a system must restore the same global identity and location.

## Coordinate and generation rules

- Store global system locations as high-precision physical offsets in the fixed right-handed starfield orientation, in metres. Store orientation as a normalized system-to-global rotation. Keep system-local physical positions and global localization as separate values.
- Subtract global positions and apply orientation in high precision before converting to renderer coordinates. Apply interstellar distance compression only after authoritative localization is resolved; it must not change global positions.
- Derive global systems, synthetic background sources and fixtures from explicit seed domains and stable identities. Keep the aggregate observational fit local and versioned; there is no runtime online catalogue dependency.
- Preserve separate identities for generated systems, synthetic sources and fixed astronomical fixtures. Synthetic sources do not become systems when approached.
- Bound generation, memory, view-query and rendered-cue work. The current population size and rendering limits are provisional and have not been benchmarked in a representative release workload.

## Main implementation areas

- Global starfield positions, fixture definitions and population generation: [`src/starfield.rs`](../../src/starfield.rs), [`src/starfield/`](../../src/starfield/).
- Active-view transform and point-source presentation: [`src/presentation/scene/starfield_view.rs`](../../src/presentation/scene/starfield_view.rs), [`src/presentation/scene/screen_space_cues/`](../../src/presentation/scene/screen_space_cues/).
- Diffuse galaxy, nebula and dust presentation: [`src/presentation/scene/starfield_layers.rs`](../../src/presentation/scene/starfield_layers.rs), [`src/presentation/scene/milky_way.rs`](../../src/presentation/scene/milky_way.rs), [`src/presentation/scene/other_galaxies.rs`](../../src/presentation/scene/other_galaxies.rs), [`src/presentation/scene/nebulae.rs`](../../src/presentation/scene/nebulae.rs).
- Shared development actions and inspection: [`docs/command-control.md`](../command-control.md).
