# Moon systems and ring interactions

**Status — Current moon scope accepted and complete (2026-12-20).** Major and minor moon generation, minor-moon presentation, continuous zoom and ring interactions are implemented. The owner has accepted the current visuals and reports smooth playback in the default system, which contains 164 minor moons. Quantified release performance has not been measured.

This page records the implementation as it stands. Ring rendering and wake details are in [Ring systems](ring-systems.md).

## Generated moon populations

### Major moons

Generation version 16 handles major moons around rocky planets and gas giants independently. Each eligible host receives a seeded occurrence draw and, when present, a host-mass-scaled satellite mass budget. Separate generation settings define occurrence, budget fractions and candidate moon masses for rocky and giant hosts. Default occurrence probabilities are 0.10 for rocky planets and 0.90 for gas giants; default budget-fraction ranges are 5×10⁻⁴–2×10⁻² and 2×10⁻⁵–4×10⁻⁴ respectively.

Each accepted moon has a seeded rocky or icy composition and material-conditioned density. Its radius is derived from its sampled mass and density. Generation places moons in the host's stable orbital interval, with eccentric-orbit clearance and three-mutual-Hill-radius sibling spacing. Regular orbital planes follow the host spin/equatorial plane with independent zero-mean Gaussian tangent-plane components (σ = 2.5° per component). Spin is initialized synchronously at the configured per-moon probability; otherwise a free spin period is sampled. Tidal evolution is not simulated. The safety limit is eight major moons per host. Unspent mass and stable orbital capacity are recorded on the host for inspection.

### Minor moons

Minor moons are separate generated bodies with stable IDs and compact physical, orbital, spin, material and shape data. Their host-conditioned population uses a truncated Poisson count with configurable support from 0 to 200 per planet. Default rates at reference host mass are 0.7 for rocky planets, 100 for unringed gas giants and 140 for ringed gas giants; the rate scales mildly with host mass. Radius follows a bounded differential size law over 3–30 km, and material-conditioned density determines mass.

Most minor moons receive low-eccentricity, near-equatorial prograde orbits. A configured high-eccentricity branch produces broader prograde and retrograde inclinations. Regular and ring-plane bodies may be synchronously rotating; spin poles and phase are evaluated analytically. Population rates and orbital distributions are tuning priors, not a census or a long-term stability solution.

## Orbits and rings

All moon positions and orientations are evaluated from versioned generated records and simulation time. The runtime uses hierarchical analytic Kepler orbits; it does not integrate moon-to-moon gravitational perturbations.

Major moons remain outside the host's complete dense ring annulus, including authored gaps, and within stable host-Hill bounds. Minor moons have no radial ordering restriction relative to major moons: they may orbit farther out, occupy a ring, or cross ring material. If a ringed host has stable overlap between its ring annulus and the regular minor-moon region, generation places two coplanar ring-plane moonlets inside that annulus when the population cap allows. A seeded 70% chance adds a third, with a small inclination spread. The complete eccentric orbit of an embedded moonlet is constrained to remain in the overlap.

Eligible minor moons produce stateless 2D ring wakes in close-particle views. The CPU evaluates ring-host candidates and selects up to eight relevant wake descriptors per ring for the shader. Wake strength combines camera proximity, ring-plane distance for inclined crossings, and a smooth fade through physical-to-presentation scale changes. See [Ring systems](ring-systems.md) for the ring-local contact and wake field details.

## Presentation and inspection

Minor-body shape generator version 2 reconstructs irregular meshes from compact seeded descriptors. Meshes and interaction envelopes are transient presentation data; the cache holds up to 256 descriptors, with uncached bodies using the shared sphere proxy. Minor-moon surface appearance version 3 selects seeded palettes from the generated material and adds procedural grain, flecks and 24–32 crater features. Major rocky and icy moons use the shared solid-body appearance path.

Minor-moon zoom is part of ordinary system navigation. In Presentation mode, minor-moon display radius is a monotonic physical-radius mapping, converted to system display units and exaggerated by a dimensionless factor of 50. Their centers and orbit paths use the host display-radius / host physical-radius factor, keeping every moonlet in its physical host-relative lane and aligned with ring gaps and bands. Adaptive and Physical mode size and position mapping remain unchanged here; Adaptive ring-host moonlets retain their existing ring-aligned mapping. The shared camera-relative render origin follows the focused moon through close range, so no moon-specific coordinate frame is needed. Changing scale while focused applies the selected mode and smoothly retargets the camera. The close-up retains its zoom curve, small near/far-plane values and ring-host moon alignment. Other visible system bodies, orbital context and rings remain available. Unresolved bodies also have physical-light presentation cues.

Presentation mode computes display-only clearance multipliers for ordered major-body and major-moon orbit lanes. Each body's extent includes its rendered surface, ring and the apoapsis envelopes of its children. The pass expands only outer lanes, and paired stellar components share one multiplier based on their barycentric separation. The same multipliers drive body positions, orbit guides and system bounds. Minor-moon orbits remain host-relative and are not spread into separate display lanes; the compressed display radii leave room for their dense populations.

Generation settings and body properties are exposed through shared validated actions and `game.inspect`. Inspection includes major-moon host budget outcomes and minor-moon material, physical, orbital, spin and shape data. Use the [command API index](../command-control.md) for request shapes and the [generation action reference](../command-control/actions/generation.md) for regeneration settings; `game.describe` provides the current runtime metadata.

Generated body names remain a separate [world-generation design item](../design/world-generation.md) and are not currently stored on moon body records.

## Current limits

Minor moons are inspected as bodies in a system view; they do not have landable terrain or a gameplay surface. Moon-to-moon perturbations and long-term orbital stability are not simulated. Presentation-mode minor-moon non-overlap is validated on the default seed-42 system at four sample times; custom or edited intersecting orbits have no general runtime collision clamp. Generated moon names are not implemented. Release-mode generation, memory and GPU performance have not been quantified.

## Implementation references

- [Major-moon generation](../../src/universe/generation/moons.rs) and [major-moon settings](../../src/universe/model/generation/major_moons.rs)
- [Minor-moon generation](../../src/universe/generation/minor_moons.rs), [population](../../src/universe/generation/minor_moon_population.rs), [orbits](../../src/universe/generation/minor_moon_orbits.rs) and [physical traits](../../src/universe/generation/minor_moon_properties.rs)
- [Minor-body shape cache](../../src/presentation/scene/geometry/minor_body_shape.rs) and [minor-moon appearance](../../src/presentation/scene/appearance/minor_moon_palette.rs)
- [Ring profiles and wakes](ring-systems.md)
- [Command API index](../command-control.md)
- [Generation action details](../command-control/actions/generation.md)
