# Minor-moon wakes in planetary rings

**Status:** Owner-approved design direction; rendering parameters remain provisional for visual tuning.

**Step 2 progress (2026-12-11):** Minor-moon shape generation now caches a volume-minimized ellipsoid of revolution fitted to the highest visual-mesh LOD's vertices in the body's local +Z spin frame, with a 2.5% enclosure margin. The cached semiaxes are replaced with the mesh on successful J-key regeneration. `game.inspect` reports the fitted axes. The owner confirmed the temporary envelope visualization against the moon mesh; a deterministic test checks all five morphology families at held-out surface samples across 16 spin phases.

**Step 3 progress (2026-12-11):** Each generated ring collects and evaluates every minor moon orbiting its host. Coplanar prograde moons can pass the physical-scale and camera-local close-particle gates; inclined and retrograde candidates remain visible in diagnostics but are deferred to later interaction steps. For shader work, the eight fixed slots are refilled each frame with the eligible wakes whose support is closest to the active close-particle patch. This is a rendering budget, not a limit on wake-producing moons in the system. `game.inspect` retains diagnostics for every candidate, including its camera-support distance and whether it won a slot. Diagnostics also include the ring-local center, proxy axes/spin axis, analytic relative velocity, provisional reach (`max proxy axis + min(2 Hill radii, 25% of ring width)`), and the still-unevaluated high-motion suppression state. This step does not apply wake shading.

**Step 4 progress (2026-12-11):** The close-particle shader now evaluates each selected spin-invariant ovaloid against the ring-plane fragment after particle-detail tiers blend. It clears particle coverage and opacity inside the fitted envelope, with a provisional feather extending 0.35 normalized ovaloid radii beyond it. Multiple clearings combine multiplicatively. The broad annulus is unchanged; Hill-scaled extension and directional wake structure remain for later iterations.

**Purpose:** Define a bounded, render-only model for wakes produced when irregular minor moons interact with a host planet's dense ring. The model uses a compact rotation-safe shape proxy and analytic ring-density/height fields. It does not simulate individual ring particles or add runtime N-body forces.

This document develops the deferred wake work in [moons and rings](moons-and-rings-implementation.md) and follows the project rules in [world generation](design/world-generation.md), [rendering and navigation](design/rendering-and-navigation.md), and [technical architecture](design/technical-architecture.md).

## 1. Goals and boundaries

The feature should make a minor moon visibly disturb nearby ring particles while preserving the detailed deformed mesh used to render the moon. A simple, generated ovaloid is used for interaction calculations. Wake fields are derived from current orbital state and presentation data; they are not persistent physical particle histories.

**DECIDED.**

- The first implementation covers a coplanar minor moon embedded in the ring annulus and a close, near-physical-scale view.
- Keep the existing inclined ring-crossing specimen as a separate fixture for later passage and 3D wake work.
- Ring wakes are rendered only by the close particle shader and never by the broad, full-annulus representation.
- Wake eligibility uses the deviation between physical and presentation scale, not a `ScaleMode` check. Set the initial tolerance to zero, so only an exactly physical scale mapping qualifies. Adaptive or exaggerated presentations normally fail this numerical gate; a future nonzero tolerance can allow near-physical views without adding a mode-specific branch. Measure the scale mapping before the fixed render-only radius multiplier.
- The default dev fixture keeps the existing forced inclined ring-crossing moon unchanged and adds a second reserved moon on a circular prograde orbit in the ring plane. Place the new moon inside the annulus and radially clear of the crossing moon's periapsis so the fixtures do not intersect. Do not change the general minor-moon generator distribution.
- Wakes are a visual approximation. Do not create authoritative ring particles, solve particle trajectories, or integrate moon-particle gravity per frame.
- The initial coplanar wake uses a rounded local clearing with propeller-like sheared wings. Inclined passages and visible vertical annulus deformation follow as a later step.

**OUT OF SCOPE:** major-moon wake effects, diffuse dust rings, full-ring changes to the annulus material, a general ring-particle simulation, and ring/moon exchange of authoritative mass or momentum.

## 2. Eligibility and scale gate

A moon contributes a wake only when all of the following hold:

1. It is a `MinorMoon` whose host has a generated dense-ring profile.
2. Its orbit intersects the ring's dense radial band. A temporary dev fixture may deliberately retain the existing reserved crossing orbit even if it lies within the host's fluid Roche estimate.
3. The absolute deviation of the scale mapping from physical is within `ε_scale`; initialize `ε_scale = 0`. This is the only scale-mode eligibility test. Do not separately inspect the `ScaleMode` enum. Measure the mapping before applying any fixed render-only radius multiplier.
4. The ring's close particle detail is active for the relevant fragments.

Define `s_display` as the presentation scale factor relative to physical scale before the fixed mesh-render multiplier. Require `|s_display - 1| <= ε_scale`. At zero tolerance, only the canonical physical mapping (`s_display == 1`) qualifies.

The effective wake weight is the product of these eligibility factors and the existing close-particle LOD weight. It fades with that LOD so the effect leaves no seam as the view returns to the broad annulus. With the initial zero tolerance, Adaptive presentations receive no wake mask whenever their scale mapping differs from physical; the rule remains numeric if a later Adaptive mapping reaches physical scale exactly.

The wake center must use the moon's current presentation position transformed into the host ring frame. Physical mass, orbital elements and shape-proxy dimensions provide interaction strength and length scales. This keeps the mask registered to the visible moon while the display transform is active.

## 3. Spin-invariant interaction ovaloid

The displayed minor moon remains its full seeded, deformed mesh. Ring interaction uses an ellipsoid of revolution that encloses the mesh over every spin phase about the body's fixed spin axis. The proxy is derived once alongside the generated shape profile or its render mesh and retained as compact presentation data; runtime evaluates only the proxy's semiaxes and orientation.

For generation-time fitting:

1. Sample the same deterministic shape descriptor used by the mesh at its mesh directions or a denser fixed direction set.
2. Transform the sampled points into the moon's spin-axis frame.
3. For each point, record axial position `z` and distance from the spin axis `ρ`.
4. Fit the smallest practical enclosing ellipse to the `(ρ, |z|)` profile, centered on the body's origin, with a small enclosure margin. Revolving this ellipse about the spin axis encloses the point's entire circular sweep, so no per-frame rotation sampling is needed.
5. Validate the fitted envelope against held-out directions or generated mesh vertices.

This is a bounded one-time shape calculation, not a runtime mesh collision. It can reuse the deterministic shape generator and does not require GPU readback. The current shape profile already has principal axes and a bounded radial deformation; the fit should follow the actual profile rather than assuming that the base triaxial axes alone contain bilobate, faceted or ridged outcomes. If the spin pole can later precess, update only the proxy orientation; refitting its dimensions is unnecessary while the local shape stays unchanged.

Keep the proxy distinct from the authoritative volume-equivalent radius and the visible mesh. It is a render-interaction approximation. The J-key `regenerate_minor_body_appearance` action advances the focused moon's shape descriptor and rebuilds its mesh and surface appearance without changing physical or orbital state. On successful regeneration, rebuild and replace the rotation envelope from the new descriptor together with the mesh; never leave the old proxy attached to the new shape. If regeneration fails, retain the previous descriptor, mesh and proxy together. If compact proxy values are ever persisted instead of reconstructed from the shape descriptor, version them with that descriptor.

## 4. Coplanar wake field

Evaluate the first wake in a local ring-plane frame:

- `x`: radial offset from the moon's ring-plane position;
- `y`: along-track distance in the ring plane;
- `z`: distance from the ring plane, zero for the first coplanar fixture.

The field combines:

- A softened, rounded clearing around the projected ovaloid, extended by a bounded gravitational influence radius.
- A pair of radially separated, S-shaped propeller wings. Inner and outer ring material shear in opposite along-track directions around a prograde embedded moon.
- A density or opacity response on the wing edges, which can read as material compressed beside the cleared path.
- A tapering recovery toward the unperturbed ring appearance.

Use the moon's mass and orbital radius for a characteristic low-relative-speed scale such as its Hill radius,

`R_H = a × (m / (3 M_host))^(1/3)`,

then bound the added clearing reach by the ring band, proxy size and encounter conditions. Relative speed should reduce the effective gravitational response for fast encounters. Wake length and recovery should depend on an explicit ring-response tuning value, not an arbitrary multiplier on the moon's surface-material label. Moon composition affects the response through physical mass/density; ring optical depth and a future collisional-refill parameter govern contrast and recovery.

For an embedded prograde moon, a single center-relative velocity is insufficient because it approaches zero at the same circular radius. Use the local differential ring flow across radial offset `x` (approximately `Δv_t ≈ -3/2 Ω x` for a Keplerian ring) to orient the two wings. For retrograde or eccentric cases, evaluate the signed moon velocity from its analytic orbit and compare it with local ring flow. This makes wake direction follow the relative flow and naturally handles the larger encounter speed of a retrograde moon.

The rounded near-field head and taper express the proposed raindrop-like clearing. The coplanar embedded case gains the paired propeller wings; a one-sided tail is more appropriate when the encounter has a clear high-speed relative-flow direction.

Apply the density/visibility response inside the existing close-particle field in `assets/shaders/ring_material.wesl`. Evaluate each selected moon's ring-local wake mask after adjacent particle-detail tiers have been blended, so the same physical clearing crosses every tier without changing apparent density at a detail transition. The CPU evaluates every candidate and fills the eight GPU slots with the eligible wake supports closest to the active camera-local close-particle patch. This is a per-frame rendering budget, not a limit on how many moons may produce wakes. Candidates outside the camera-local close-particle support carry zero weight.

## 5. Inclined ring-plane crossings

After the coplanar field is accepted, extend it to inclined moons. Evaluate the moon's signed distance and normal velocity relative to the ring plane, and identify ascending and descending node passages analytically from the orbit. Fade the interaction with distance from the plane and encounter speed.

Each passage can produce a local sequence: particles lift toward the approaching moon, a small opening forms at the crossing, and a vertically displaced wake trails the passage and decays with the ring-response time. Evaluate the recent crossing age from absolute orbital time rather than accumulating frame-by-frame particle state. This creates repeatable pause, resume and time-seek results.

The current annulus carrier is flat: its vertex shader writes zero height, and its fragment shader changes shading and particle coverage only. Fragment shading can suggest relief, but it cannot create a displaced silhouette or true depth. Represent vertical crossings with a bounded local wake patch mesh or similarly localized geometry driven by the analytic height field; keep the rest of the annulus unchanged. A globally dense, deforming annulus mesh is not required for this localized effect.

## 6. Clock ownership and high time scales

Moon orbital positions use `SandboxClock.elapsed_seconds`. Ring particle phases use the presentation-only `RingMotionClock`, which limits visible ring motion to keep the fine shader pattern readable at accelerated simulation rates.

The current default sandbox rate is 86,400 simulated seconds per real second. Ring animation is capped at 648 simulated seconds per real second, with the transition to the cap completed by 6,480 seconds per real second. Therefore, at the default rate the ring pattern advances 133⅓ times more slowly than moon orbital state. This is an existing presentation choice, not a physical-time invariant.

**DECIDED clock policy for wakes:** keep the existing ring presentation clock for fine particle texture; derive wake center, orbital velocity, proxy orientation, and crossing age from the current moon state and absolute sandbox time. The macro wake is a stateless analytic field that follows the moon, not a record of individual grain trajectories. Fine particle detail may slide more slowly beneath that macro field at extreme time scales.

To keep fast motion legible, fade or suppress wakes when their projected motion per rendered frame exceeds a tuned screen-space threshold. For initial visual checks, start from a known matched time and use a time scale at or below 648, where the clocks advance at the same rate, or pause at a fixed current state. Lowering the rate does not erase any ring-phase offset accumulated earlier under high warp; the current ring clock advances by scaled deltas. If the split-clock result is visually poor, the alternatives are to advance ring phase from full sandbox time (with increased animation/aliasing risk) or to render moon motion from a shared slowed presentation clock (which makes the rendered moon diverge from authoritative orbital time). Revisit those alternatives only if the approved split-clock model fails visual review.

## 7. Implementation plan

### Step 1 — Paired default ring-interaction fixtures

- Keep the existing reserved ring-crossing moon and its orbit, seed, shape and physical values unchanged.
- Add a second reserved minor moon to the same innermost gas giant. Give it zero eccentricity and align its angular-momentum direction exactly with the host spin pole, making it prograde and coplanar with the ring plane.
- Place the embedded orbit in the inner part of the annulus, radially inside and clear of the crossing moon's periapsis. This keeps both fixtures available without intersecting orbital paths.
- Keep ordinary generation profiles and random orbital-plane sampling unchanged.

**Gate:** inspection confirms the original crossing fixture is unchanged and the new reserved moon has zero eccentricity, a pole matching the host spin, and a circular orbit inside the ring annulus.

### Step 2 — Generate and validate the rotation envelope

- Derive the spin-swept ovaloid from the same deterministic shape profile used for the rendered mesh.
- Store only compact semiaxes and the spin-axis orientation in presentation data; avoid per-frame mesh fitting or rotation sampling.
- Recompute and replace the ovaloid whenever the focused minor-moon appearance is regenerated through the existing J-key action. A failed regeneration retains the existing mesh and proxy.
- Add deterministic geometric checks that sampled surface points at varied spin phases lie inside the proxy.

**Gate:** the proxy encloses bilobate, faceted, ridged and triaxial reference shapes over their full spin cycle, with bounded generation work. Repeated J-key regeneration produces a matching mesh/proxy pair; a rejected regeneration leaves both unchanged.

### Step 3 — Add eligibility and shader inputs

- Evaluate all ring-host minor moons independently. A coplanar prograde moon can contribute when it passes the physical-to-presentation scale tolerance and close-particle-detail gates. Do not add a separate `ScaleMode` check. Keep inclined and retrograde candidates in diagnostics but defer their visual contribution to the later relative-flow and 3D-passage work.
- Transform the current displayed moon position and spin axis into the ring-local frame.
- Evaluate every current ring-host minor-moon candidate, then pack the eight eligible descriptors whose wake supports are closest to the active camera-local close-particle patch. Keep diagnostics for all candidates, including the distance score and whether each candidate is packed. The shader evaluates each packed descriptor independently; the eight slots limit per-frame rendering work, not the number of wake-capable moons in a system.
- Add read-only wake diagnostics to `game.inspect`: eligibility/reason, proxy dimensions, ring-local position, relative velocity, effective reach, wake weight and high-motion suppression state.

**Gate:** descriptors are populated for eligible candidates, with no wake contribution in the broad annulus or when scale deviation exceeds the configured tolerance; at the initial zero tolerance, only exact physical scale mapping qualifies.

### Step 4 — Implement the coplanar prograde field

- **Initial iteration:** evaluate the ring-plane fragment against each selected spin-invariant ovaloid after particle-detail tiers blend. Fade particle coverage and opacity outside its fitted surface; keep the clearing inside the close-particle field. The current edge feather is 0.35 normalized ovaloid radii.
- Add bounded Hill-scaled reach around the fitted ovaloid.
- Add paired radial/along-track propeller wings using local Keplerian shear.
- Blend density/opacity depletion and edge enhancement into the close particle shader only.
- Evaluate the field from current sandbox-time moon state; do not retain per-frame particle or wake history.

**Gate:** the ovaloid clearing appears only in the close-particle field for eligible candidates, matches the spin-invariant proxy, fades smoothly across its edge, and remains continuous across particle-detail tiers. Later propeller and Hill-scale components must remain stable at paused time, follow the moon without discontinuities, and leave the ring unchanged outside the local particle field.

### Step 5 — Relative-velocity and ring-response tuning

- Add signed orbit velocity for retrograde and eccentric cases.
- Tune a bounded speed response and explicit ring refill/recovery parameter. Keep these controls separate from moon surface material.
- Suppress or fade the effect using projected motion per frame when fast-forward would make it jump or smear.
- Compare paused, normal-rate and fast-rate behavior; verify direct time seeks reproduce the same current wake.

**Gate:** reversing orbital direction reverses the relative-flow response; high-speed encounters do not produce oversized or persistent clearings.

### Step 6 — Inclined node crossings and local 3D patches

- Compute node locations, crossing phase, signed height and normal encounter speed analytically.
- Add approach, passage and decaying out-of-plane wake profiles.
- Render the local height field with bounded patch geometry while preserving the flat annulus elsewhere.

**Gate:** both nodes behave correctly, wake height and direction follow the signed passage, repeated crossings remain deterministic, and the feature fades away outside the active close-particle view.

### Step 7 — Visual and performance review

- Review fixed-seed views at paused times, normal time and a controlled fast-forward rate; include prograde, retrograde and inclined cases.
- Check the current camera LOD gates, the transition to the annulus representation, night-side lighting, ring-plane viewing angles and shape-proxy fit.
- Measure shader or patch costs only if the active close-particle workload shows a slowdown; keep active wake count and generated patch memory bounded.
- Update `game.describe` for any runtime tuning controls and route supported changes through the shared typed action/query contract.

## 8. Acceptance criteria

- The moon's visible mesh remains unchanged by the wake approximation, and the spin-swept proxy contains it through a full spin cycle.
- A wake appears only for eligible minor moons in close particle views whose physical-to-presentation scale deviation is within tolerance. The initial zero tolerance allows only exact physical scale mapping; the broad-annulus representation remains wake-free.
- Regenerating a focused minor-moon appearance with J updates its interaction proxy to match the new shape. Failed regeneration preserves the previous descriptor, mesh and proxy.
- The coplanar prograde case shows an attached rounded clearing, two readable sheared wings, bounded edge-density response and recovery.
- Retrograde relative flow changes the wake direction and strength coherently. Eccentric motion does not detach the field from the moon.
- Pausing or seeking to the same sandbox time gives the same wake state. Fine grain may use its presentation clock, but the macro wake follows the current moon state.
- Inclined passages create localized, decaying out-of-plane structure without deforming the entire annulus.
- No authoritative ring particles, per-particle gravity, or unbounded per-frame allocations are introduced.

## 9. Scientific and implementation references

- Seiß et al., [“Structures induced by small moonlets in Saturn's rings”](https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2005GL022506): simulated propeller gaps, adjacent density wakes, Hill-scaled radial structure and azimuthal extent related to moonlet mass and ring viscosity.
- NASA/JPL Cassini, [“Cassini Targets a Propeller in Saturn's A Ring”](https://pds-rings.seti.org/press_releases/pages/PIA21xxx/PIA21433.html): observed central gap, flanking density enhancements and wavy edges.
- NASA/JPL Cassini, [“Embedded Moons Sculpt Saturn's Rings”](https://pds-rings.seti.org/press_releases/pages/PIA23xxx/PIA23167.html): Daphnis's trailing, diminishing waves, including largely vertical structures and collision-shaped crests.
- [Current ring particle shader](../assets/shaders/ring_material.wesl) — close particle field and flat annulus carrier.
- [Minor-body shape profile](../src/presentation/scene/geometry/minor_body_shape_v2.rs) — deterministic shape axes and radial deformation bounds.
- [Sandbox clock](../src/universe/time.rs), [ring presentation clock](../src/presentation/scene/ring_motion.rs), and [moon position evaluation](../src/presentation/scene/body_positions.rs) — separate time sources that wake evaluation must respect.
