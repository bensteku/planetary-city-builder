# Stellar appearance

## Scope

The accepted ordinary-star renderer covers 35 supported O–M MK groups and luminosity classes I–V. It uses one shared visual model; class changes affect the temperature-driven palette and a deterministic profile derived from physical properties. Brown dwarfs, white dwarfs, neutron stars and black holes are separate body kinds with accepted M1 visuals; their current behavior is summarized in the [M1 final report](../milestones/M1-final.md). Peculiar ordinary spectral classes remain outside the current renderer.

## Physical and presentation inputs

Mass, radius, luminosity and spin are authoritative body properties. Effective temperature is derived from luminosity and radius using Stefan–Boltzmann. That temperature drives the blackbody-inspired surface and scene-light color. Luminosity sets source power. The renderer recomputes its inputs from the current body record, so physical edits do not leave a stale appearance profile.

Per-star appearance layouts are seeded and reproducible. Mass, radius, temperature and absolute spin tune the profile's activity, feature scale and event timing; they do not change authoritative stellar properties.

## Visual layers

- The photosphere shader combines broad, evolving surface structure, fine granulation and seeded magnetic active regions and spots.
- The atmosphere shader presents corona structure, loops, filaments, jets and eruptive activity around the limb.
- Each star has its own temperature-colored point light. Its range covers the farthest receiving body in the system with a presentation margin. Stellar visibility and blockers contribute to received illumination.

These are presentation effects. The game does not simulate stellar plasma or magnetic fields, and surface activity does not change emitted physical luminosity.

## Scale and inspection

Physical body radii remain unchanged. Physical scale renders those radii directly; Adaptive and Presentation modes use accepted display mappings that compress the size range, including very large stars. Physical scale uses inverse-square illumination; Adaptive and Presentation apply bounded per-body illumination mapping for readability. Display mapping does not change physical records or intrinsic luminosity.

Ordinary MK class is an approximate inspection label derived from the current physical record, not a stored second source of truth or a spectral-line analysis. Generation supports all 35 groups; details of class-conditioned sampling and population weights are in [world generation](world-generation.md#521-stellar-population-and-classification). The renderer-facing implementation is organized under `src/presentation/scene/appearance/` and the `star_surface.wesl` and `star_atmosphere.wesl` shaders.
