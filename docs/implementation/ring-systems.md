# Ring systems and minor-moon wakes

**Status — Accepted current presentation behavior.** Ring rendering and minor-moon wakes are implemented and owner-reviewed, including the smooth wake fade through zoom-scale changes.

## Ring profile and presentation

A ring is compact deterministic host data containing radial bounds, material appearance, bands, gaps and optical-depth values. The default development system assigns a ring to its innermost eligible gas giant; occurrence remains configurable for generated systems.

The visible disk uses a flat annulus carrier. Smooth annulus and close-particle views share the same ring-local radial profile and gaps. Particle detail is generated deterministically near the camera and fades into the smooth annulus with distance; it is not represented by persistent particle entities. Differential motion, analytic host and ring shadows, and ringshine use the shared profile.

Major moons remain outside the full dense annulus, including its gaps. Minor moons may orbit inside it or cross it. Where stable ring-plane orbital space exists, generation embeds two coplanar minor moonlets when the population cap permits and may add a third. Full orbit details are in [Moon systems and ring interactions](moons-and-rings-implementation.md).

## Minor-moon wakes

Eligible minor moons shape seeded ring-site positions through a stateless 2D wake map. The map uses the moon's current analytic position, velocity and sandbox time to create radial expansion, relative-flow shear and a contact opening. It does not create persistent trails, 3D grains, local wake meshes or per-particle simulation.

For inclined moons, analytic orbit nodes determine whether a crossing enters the dense ring band. The fitted spin-invariant body envelope supplies the ring-plane contact ellipse. Wake weight combines camera proximity, distance from the ring plane and a smooth scale-match fade; the fade reaches zero when the maximum relative deviation in orbit or displayed host/moon radius mapping reaches 25%. Up to eight camera-relevant wake descriptors are packed per ring for the shader.

Shader slots are ranked by combined wake relevance. Focusing a moon does not reserve a slot if more than eight candidates are simultaneously relevant.

`game.inspect` reports candidate eligibility, node and contact geometry, scale-match and ring-plane weights, total wake weight, and shader-slot selection. `game.describe` documents supported ring and wake behavior.

## Implementation references

- [Ring material shader](../../assets/shaders/ring_material.wesl)
- [Wake selection](../../src/presentation/scene/ring_wakes/evaluate.rs) and [candidate evaluation](../../src/presentation/scene/ring_wakes/candidate.rs)
- [Wake scale and plane-distance math](../../src/presentation/scene/ring_wakes/math.rs)
- [Ring-plane contact geometry](../../src/presentation/scene/ring_wakes/encounters/contact.rs) and [node geometry](../../src/presentation/scene/ring_wakes/encounters/geometry.rs)
- [Shared actions and inspection API](../command-control.md)
