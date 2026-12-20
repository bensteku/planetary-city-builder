# Ring systems and minor-moon wakes

**Status (2026-12-20):** The owner has accepted ring presentation and the 2D minor-moon wake behavior after visual review. A zoom-out wake fade has since been added to the physical-to-presentation scale handoff; visual review of that follow-up is pending. This page records the current implementation contract. It does not redefine milestone allocation.

## Ring profile and presentation

A generated ring is compact, deterministic, versioned host data: a seeded radial profile with bounded inner and outer extents, material appearance, bands, gaps and optical-depth values. The default development startup forces a ring on its innermost eligible gas giant through the ordinary generation configuration; general ring occurrence remains independently configurable. Major moons are kept outside the complete dense annulus. Minor moons may occupy or cross it.

The ring uses a flat annulus carrier. The close-particle field and smooth annulus share the same ring-local radial profile and authored gaps. Distant views remain smooth; seeded particle detail is limited to the camera-local close region and fades back to the annulus by camera distance. Particle sites and detail tiers are deterministic shader evaluations, not authoritative particles, entities or a simulated buffer. The disk has no geometric thickness.

Ring material coordinates remain fixed as detail and motion change. Local Keplerian phase drives visible differential motion, with the presentation clock limiting fine-pattern speed at accelerated simulation rates. A phase-quality fade avoids unsafe interpolation at high rates. Analytic shadows and ringshine use the shared radial profile so their band and gap structure agrees with the visible ring.

## Minor-moon wakes

Wakes are enabled for eligible minor moons in close-particle views. Their weight combines camera proximity, ring-plane proximity for inclined crossings, and a smooth physical-scale match fade. The last fades from full strength to zero as the maximum relative deviation in orbit, host radius or moon radius mapping reaches 25%; this prevents a hard cutoff on the first zoom frame that leaves physical scale. In a ring-host minor-moon local view, orbit offsets are intentionally scaled by `DisplayScale::PHYSICAL_RADIUS_MULTIPLIER` so moons remain aligned with displayed ring bands. The CPU evaluates all ring-host minor-moon candidates, then packs at most eight camera-relevant eligible wake descriptors per ring.

The shader transports seeded ring-site centers through the existing 2D wake map: radial expansion, shear aligned to moon velocity relative to local ring flow, and diversion around the fitted moon contact footprint. Ring bands and authored gaps remain in material coordinates. The map changes particle positions and expected site density while preserving the rigid grain silhouettes and rendered moon occlusion.

For an inclined moon, analytic ascending and descending nodes determine eligibility; at least one node must enter the dense ring band. The spin-invariant fitted ellipsoid is intersected with the ring plane to produce the instantaneous contact ellipse. Its center and axes define the clearance footprint as it grows toward contact and shrinks to zero at tangency.

Let `d` be the moon center's absolute distance from the ring plane, `h_c` the fitted body's vertical half-extent, and `R_w` the finite wake support. The inclined response weight is one through `h_c`, fades with `1 - smoothstep(h_c, R_w, d)`, and is zero at or beyond `R_w`. It multiplies the existing close-camera weight. Coplanar moons retain unit plane weight and the accepted coplanar response. As an inclined moon departs, the planar map weakens continuously and the ordinary ring field closes the opening.

The wake is a stateless rendering approximation from the current analytic moon position, velocity and sandbox time. It follows the moon's current projection on the ring. It does not create lifted particles, 3D grains, local wake meshes, annulus deformation, persistent crossing trails or per-particle simulation.

## Inspection and verification

`game.inspect` reports candidate eligibility, node geometry, contact-section axes and offset, `scale_match_weight`, `ring_plane_distance_weight`, overall wake weight and shader-slot selection. A candidate rejected because of shader capacity reports `eligible_but_outside_top_visible_wakes`; a wake that fades with zoom reports the scale deviation and match weight. `game.describe` documents supported ring and wake behavior. Shared game actions remain the only supported mutation path.

Headless checks cover node geometry and dense-band eligibility, fitted-ellipsoid contact sections, plane-distance fade bounds and invalid inputs. A release renderer load compiled the WESL path without logged shader errors. The owner visually reviewed crossing approach, contact and departure, both crossing directions, varied inclinations, ring edges, authored gaps and repeated time seeks; the accepted 2D feature is closed. Work remains bounded by finite wake support and the existing eight shader slots.

## Implementation references

- [Ring material shader](../../assets/shaders/ring_material.wesl)
- [Wake candidate evaluation](../../src/presentation/scene/ring_wakes/candidate.rs)
- [Wake math and plane-distance fade](../../src/presentation/scene/ring_wakes/math.rs)
- [Ring-plane contact geometry](../../src/presentation/scene/ring_wakes/encounters/contact.rs) and [node geometry](../../src/presentation/scene/ring_wakes/encounters/geometry.rs)
- [Shared actions and inspection API](../command-control.md)
- [Satellite and minor-body implementation](moons-and-rings-implementation.md)
