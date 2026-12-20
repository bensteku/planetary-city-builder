# Gas-giant storm implementation guide

**Status** — Proposed M1.5 follow-up. Source baseline `e48e344`, gas appearance version `22`.

**Objective** — Give ordinary and major storms a recognizable footprint, their own evolving cloud structures, and a visible effect on the surrounding gas. Use the same storm model for bands and jets and for marble. A major storm should read at full-disk scale, with its interior structure visible closer in.

The first implementation should produce one legible storm on each style with the current palette. Evaluate those two examples before changing the palette generator. Size, edge motion, internal circulation and background deflection can all be evaluated from seeded parameters and sandbox time. They fit the M1.5 shader-first approach in [DESIGN.md](../../DESIGN.md) without a runtime fluid solve or a dependency change.

## 1. Baseline and failure modes

Both gas branches start with the undeformed body-local sphere direction. The shader calls `advect_gas_direction`, then calls `apply_gas_storm_flow` and uses its result to measure storm coverage. Seeded storm placement, the storm's internal texture and the surrounding cloud flow therefore all use the same warped coordinates.

| Source at baseline | Effect | Replacement |
|---|---|---|
| `advect_gas_direction`, around line 236 | A per-fragment rate `j(p)` samples longitude `λ - Φj(p)`. Across a storm, two nearby points acquire additional separation `−ΦΔj`. Opposite signed jets can stretch the footprint substantially. | Sample storm geometry from the undeformed direction and one moving center. Maintain background jet motion in the ambient sampler. |
| `apply_gas_storm_flow`, around line 511 | The position blend `(1−w)q + w Rot(α)q` contracts the sample strongly near `w=0.5` and `α=π`. The blend also rotates in unscaled tangent coordinates, so for an ellipse even a pure rotation there changes the normalized radius. | Rotate cloud lookup coordinates in the ellipse's normalized frame. Evaluate coverage before rotation. |
| `cloud_wind.rs`, with consumers at shader lines 271, 542–544, 647 and 898 | Wrapping `Φ` before multiplying by a noninteger rate changes an angle by a fraction of a turn at reset. At `j=0.9` the residual jump is `36°`. The vortex's integer harmonic also loses periodicity when multiplied by its fractional radial weight. | Wrap each final linear phase after applying its rate. Use periodic functions for bounded spatial modulation. Blend evaluated cloud layers wherever two independently rotating layers meet. |
| Marble tint loop around line 684 and banded accumulation around line 1040 | Most interior variation is inherited from the ambient field. The two styles have different tint and wake logic. The banded late major tint can suppress the rim and small details. | Evaluate a common storm interior and transition, then composite it once over the style-specific ambient color. |
| Banded wake sign around line 1102 and marbled wake sign around line 725 | The former uses a latitude sine, the latter the sign of the sampled jet. Neither subtracts the storm's motion. | Derive upstream, downstream and trail speed from the wind in the moving storm's frame. |

Source references are to the current [WESL shader](../../assets/shaders/solar_mapped_material.wesl) and [wind phase implementation](../../src/presentation/scene/appearance/cloud_wind.rs). Function and field names are the primary anchors. Line numbers will move during implementation.

## 2. Coordinate, time and data contracts

### 2.1 Body-local storm frame

Let `p` be the normalized direction from the undeformed sphere varying. Local `+Z` remains the spin pole. For each storm, generate and retain a unit center `c₀`, nominal angular radius `R`, and aspect ratio `A` (east-west width divided by north-south height). The current profile stores `√A`. Keep storm centers at their generated latitude in the first prototype. Positive longitude increases from local `+X` toward `+Y`.

```text
c(t) = rotate_z(c₀, α_drift(t))
e(t) = normalize(cross(Z, c(t)))
n(t) = cross(c(t), e(t))
a = R √A                         east semiaxis, radians
b = R / √A                       north semiaxis, radians

h = clamp(dot(p, c), -1, 1)
s = p - h c
θ = atan2(length(s), h)
u = θ / length(s) * (dot(s, e), dot(s, n))
q = (u.x/a, u.y/b)
r = length(q)
```

Reject `h <= 0` before projection so the antipode cannot produce a second storm. At the center use the limit `θ / length(s) = 1`. Current storm centers satisfy `abs(c₀.z) <= 0.72`, so the east basis is well-conditioned. A future polar placement rule would need a continuous transported basis. Use a conservative `dot(p,c)` rejection for distant fragments before calculating the exact logarithmic map. Derive its angular bound from `max(a,b) * support_radius`, where `support_radius` includes the largest possible ripple and the furthest reach of each effect, including wake width. Cap the angle at `π/2` under the hemisphere guard. Fade any exterior deformation smoothly to zero before that guard. The generated `R` values can be used as radians. This changes the old `sin(θ)` chord interpretation slightly, especially at the ends of wide ovals.

For a background warp, map a shifted local point back to the unit sphere using the inverse. A small-`|u|` branch can use the corresponding limit.

```text
v = e*(a*q.x) + n*(b*q.y)
d = length(v)
sphere(c,q) = cos(d)*c + (sin(d)/d)*v
```

The area scale `a*b = R²` is exact in the tangent chart. The spherical area element differs by `sin(θ)/θ`, so spherical footprint tolerances should account for the chart's curvature, particularly for very wide storms.

### 2.2 Clocks and signed phases

Use sandbox time and the existing wind speed multiplier offsets. Let `t` be sandbox elapsed seconds, `m` the current `W` multiplier, `O_b` and `O_f` the existing bulk and fine offsets, `k_f` the generated fine turnover multiplier, and `Ω = cloud_wind_speed_m_s / body_radius_m`. Evaluate these in `f64` on the CPU.

```text
t_bulk = m*t + O_b
t_fine_rel = t*(1000*m*k_f - m) + O_f*k_f - O_b
wrap(α) = α mod τ, in [0,τ)

α_drift  = wrap(Ω*j_storm*t_bulk)
α_core   = wrap(seed_phase_core   + Ω*k_core*t_bulk)
α_collar = wrap(seed_phase_collar + Ω*k_collar*t_bulk)
α_edge   = wrap(seed_phase_edge   + Ω*k_edge*t_bulk)
```

Use `j_storm = 0.70*j_ambient_at_seeded_latitude` initially. Compute the ambient rate from the signed lane model in §5 with longitude noise disabled for this generation-time sample. Track the authored signed circulation separately from drift. Use the existing signed circulation harmonic `k` as a rate seed, for example `k_core=0.45*k`, `k_collar=1.15*k`, `k_edge=0.18*abs(k)`. Values are tuning starts. A storm near a jet reversal may move slowly, and that is an acceptable fixture. The `W` action must preserve all material phases at the instant it changes rate. A pause or a time seek must evaluate the same phase for the same time and wind state independently of prior frames. Keep the analytic planet spin separate.

Implement a signed phase helper in `cloud_wind.rs`. Guard nonfinite inputs and the zero-rate case. A representative Rust implementation follows. Use a time remainder so the product stays bounded before narrowing. Use the `f64` phase or its sine/cosine for CPU center calculation, then narrow the result for the GPU. For angle inputs to WESL, a narrowed value extremely close to `τ` is equivalent to zero for sine and cosine.

```rust
fn wrapped_phase(elapsed_seconds: f64, angular_rate: f64, offset_rad: f64) -> f64 {
    use std::f64::consts::TAU;
    if !elapsed_seconds.is_finite() || !angular_rate.is_finite() || !offset_rad.is_finite() {
        return 0.0;
    }
    let offset_rad = offset_rad.rem_euclid(TAU);
    if angular_rate == 0.0 {
        return offset_rad;
    }
    let period_seconds = TAU / angular_rate.abs();
    if !(period_seconds.is_finite() && period_seconds > 0.0) {
        let phase = elapsed_seconds * angular_rate + offset_rad;
        return if phase.is_finite() { phase.rem_euclid(TAU) } else { 0.0 };
    }
    (elapsed_seconds.rem_euclid(period_seconds) * angular_rate + offset_rad).rem_euclid(TAU)
}
```

### 2.3 Seeded traits and render uniforms

The first pass can reuse the existing appearance seed, feature directions, radii, colors, shape profiles and flow traits. Derive additional cloud offsets from a dedicated per-storm stream or stable per-slot seed. Preserve the existing base, style, jet and geometry seed versions and their draw order. `GAS_GIANT_APPEARANCE_VERSION` reports the resulting appearance algorithm. Increase it when the new shader path is accepted and document the difference from `GAS_GIANT_BASE_APPEARANCE_VERSION` and `GAS_GIANT_STORM_DYNAMICS_APPEARANCE_VERSION`. The current seed-42 showcase has a guaranteed major storm based on seed and stable body path. Keep that fixture useful for before/after comparisons.

| Data | Proposed representation | Writer |
|---|---|---|
| Seed center and nominal radius | Existing `features[i].xyz/w`, also used by other body types for their own features | `surface_features.rs` |
| Moving center and drift rate | New `storm_runtime_centers[i] = vec4(center_body_local, drift_rate_multiplier)` for active gas slots | Once per body update, through the common phase helper |
| Interior, collar and edge angles | New `storm_runtime_phases[i] = vec4(core, collar, edge, 0)` | Same per-body update |
| Shape and white-cloud strengths | Existing `storm_profiles`, `storm_flow_profiles`, and major flag in `storm_colors[i].a` | Existing appearance generation |
| Jet lane data | Repack `jet_speed_profiles[i]` to `(effective_signed_rate, bulk_angle, fine_relative_angle, 0)` during §5 | Per-body update from deterministic rate calculation |

Use `MAX_GAS_GIANT_STORMS` and `MAX_GAS_GIANT_BANDS` on the Rust side and matching fixed sizes in WESL. Initialize inactive slots to zero. For runtime storm arrays, update the Rust `SolarMappedUniform` and WESL `SolarMappedLighting` declarations in the same order using the existing `vec4` packing. Include new arrays in the material-change comparison in `update_body_proxies`. Construct only the active storm entries and keep all state on the existing material. Initialize newly created materials with time-zero storm centers or have the proxy update populate the current-time fields before a render can use them. The vertex and fragment paths can then read the same moving center. On the CPU, reuse the phase/center helper in `game.inspect` so camera placement can be checked independently of whether relief is visible.

## 3. Coverage, internal dynamics and color composition

### 3.1 A closed boundary with bounded deformation

Ship the first geometry checkpoint with `r_edge=1`. Then add angular ripple modes in the storm frame. Use the center as a defined inside case before evaluating `atan2(q.y,q.x)`. Use independently seeded offsets `δ_i`. Vary the angular pattern with integer multiples of the wrapped edge phase. One starting profile follows.

```text
φ = atan2(q.y, q.x)
a₃ = 0.035 * edge_irregularity
a₅ = 0.020 * edge_irregularity
a₇ = 0.012 * edge_irregularity

edge(φ,t) = 1 + a₃ cos(3φ + α_edge + δ₃)
              + a₅ cos(5φ - 2α_edge + δ₅)
              + a₇ cos(7φ + 3α_edge + δ₇)
r_edge = edge / sqrt(1 + (a₃² + a₅² + a₇²)/2)
s = r - r_edge
coverage = 1 - smoothstep(-edge_width, edge_width, s)
```

The modes exclude a fixed radius offset and center displacement. In this normalized chart, the footprint area is `½∫r_edge² dφ = π` up to numerical error by orthogonality. The initial generated irregularity range keeps the outer silhouette perturbation under about `9%` of the normalized radius. It stays star-shaped, so each spoke has one crossing. Keep softness separate from irregularity. Start with `edge_width = lerp(0.05, 0.18, edge_softness)` in normalized radius, and widen at subpixel scales based on the footprint of the signed distance if needed. The coverage core should remain near full weight for a readable storm. A large scale-dependent cutoff that erases the core would defeat that goal.

For the first shader patch the geometry helper can return `q`, `r`, `r_edge` and `coverage`. Use that helper for the fragment mask and any storm relief that remains in the vertex shader. Sample lighting normals independently. The coverage calculation belongs upstream of all cloud noise, except the explicit bounded edge pattern. Edge motion remains present when fine detail is filtered out. [Hubble's observed width and aspect oscillations](https://assets.science.nasa.gov/content/dam/science/missions/hubble/releases/2024/10/STScI-01J9S94G5SYA0TJY2STEXDJH9M.pdf) support a moving boundary and a prominent collar as visual references. The analytic ripple modes here are an art control.

### 3.2 Interior coordinates

Make two local texture lookups whose radial support overlaps. Evaluate each lookup with its own final wrapped angle. Crossfade their sampled values over the collar annulus. Use the original `q` for coverage throughout. The rotation convention is backward sampling, so an increasing angle translates the visible texture forward.

```text
q_core   = Rot(-α_core)   q
q_collar = Rot(-α_collar) q
collar_weight = smoothstep(0.45,0.69,r) * (1-smoothstep(0.93,1.13,r))
texture = mix(core_field(q_core), collar_field(q_collar), collar_weight)
```

Start with a broad seeded noise sample in core coordinates and a stretched, broken filament sample in the collar. Use a smooth curved coordinate in the collar, for example `Rot(0.8*(r-0.70)) q_collar` before sampling anisotropic noise. Modulate filament brightness and thickness along the collar so a uniform painted ring does not dominate the disk. Animate bigger swirls in the broad core field at both inspection distances and reserve the finest cloud grain for the existing close-detail weights. Filter high-frequency texture independently of the footprint.

Add one or two seeded off-center eddies after the two rotating bands read clearly. Place their centers in `q_core` within radius `0.60`, with normalized support radii around `0.15–0.30`. For each eddy, take a smooth, radially weighted rotation of `q_core-e`, add back the center `e`, then sample the resulting texture. An angle such as `falloff * (β_static + 0.45*sin(α_core + δ_eddy))` is periodic at phase wrap because the fractional weight is outside the sine. Keep support within the core and use different centers, scales and rotation signs. Do this only for texture lookups. Start with one or zero eddies on ordinary storms and up to two on major storms when their projected size supports them. At whole-disk size they should add broad structure. At close range they can carry fine filaments.

### 3.3 Color roles and compositor

Do the first pass with the current per-storm linear RGB from `storm_colors[i].rgb`. Derive a deep supporting tone by lowering the main color's value, and a light tone by mixing with a bounded amount of the planet's accent color. Use the core and collar samples to vary the mix. Paint pale cloud threads and loose patches into this interior with sparse masks and the existing white-cloud strengths. Keep a distinguishable main hue over most of the core, even when a large patch of white cloud is present. Composite a plain mask first to make the boundary debuggable before introducing those layers.

At the interface mix the outer storm tone with the **sampled, deflected ambient color**. This lets different belts and patches contribute different colors around one storm. A simple implementation uses `storm_mix = mix(outer_tone, interior_color, 1 - smoothstep(-0.25, 0.05, s))`, with `outer_tone` itself a mix of supporting color and ambient color. Follow with `mix(ambient, storm_mix, opacity*coverage)`. Provisional opacity can be `clamp(0.92*prominence,0.65,1)` for major storms and `clamp(0.86*prominence,0.50,0.98)` for ordinary storms, subject to whole-disk review. White material in an exterior wake uses a separate mask and contributes outside coverage. Apply the common illumination gain after compositing, once, so both gas styles follow the same lighting path. The current material converts sRGB inputs to linear before the shader.

Evaluate storm interiors only inside local support. If two storms overlap, composite in a fixed priority order, higher-priority storm last. Stable reverse slot order is sufficient because slot zero holds the major storm. The overlapping shapes still have independent geometry. For debugging record both slots and include an overlap case in the visual matrix. This is a bounded visual approximation of overlapping storms.

## 4. Flow around the storm and downstream wake

### 4.1 Relative wind

At fixed latitude `λ_c` the signed local eastward velocity from a longitude rate is `R_planet cos(λ_c) * dλ/dt`. In the prototype, sample and hold a nearby ambient jet multiplier at the center latitude and use the same lane table as the ambient shader. Use the signed rate at the seeded longitude with rate-boundary noise disabled, exactly as for drift. This yields one upstream direction per storm and keeps the wake from changing sign across individual pixels. If later visual review needs different flanks where a storm straddles two jets, sample the signed wind north and south of its center and transition smoothly between their respective contributions.

```text
U_relative = cloud_wind_speed_m_s * cos(λ_c) * (j_ambient - j_storm)
x = sign(U_relative) * q.x        positive downstream, ellipse-normalized
y = q.y
```

Use unaccelerated `U_relative` for the strength curve. `W` and `T` change the speed at which motion is played. They should not change the shape or brightness of the wake at a fixed wind phase. Begin with `g = smoothstep(5, 45, abs(U_relative))` as a dimensionless deflection strength using m/s thresholds. At near-zero relative wind, exterior deflection and the downstream wake fade out. Interior circulation and wake strength have separate profiles. Marble currently shares the zonal transport. Use it as the marble wind proxy for this pass. A future nonzonal marble velocity can project into the same storm frame.

### 4.2 Bending actual belts and marble veins

For an idealized, uniform flow past a unit circle, in the normalized chart use the streamfunction `ψ = U*y*(1-1/r²)` outside `r=1`. This follows from combining uniform flow and a two-dimensional dipole. The boundary is a constant-`ψ` contour, so the velocity derived from it is tangent there. The chart maps the unit circle to the storm's ellipse on the sphere. Use this as a basis for a local shader coordinate remap with compact support.

For a first pass, bend the transverse lookup coordinate, then optionally add a smaller longitudinal displacement to convey flow near the leading edge. Define `d = r / r_edge` for the bounded edge shape and use `d=0` at the center.

```text
outer_fade = 1 - smoothstep(1.45, 2.8, d)
inner_fade = smoothstep(0.70, 0.90, d)
warp_weight = g * outer_fade * inner_fade
q_bg.x = q.x
q_bg.y = q.y * (1 - warp_weight / max(d², 1))
```

In the circular, full-strength limit, the ambient transverse coordinate at the boundary follows the streamline constraint. The variable edge radius and fades make the actual remap a visual approximation. Under weak flow it bends the texture partway around the spot. At full strength the coordinate compression near the rim can produce thin lines. Filter their texture footprint and check whether the collar covers that region before choosing a lower strength cap. Keep the warp smooth in the transition and zero outside its support. A narrow-band debug stripe should visibly curve along both sides and reconnect downstream.

Map `q_bg` back to the sphere and use that direction for ambient sampling. Feed both band phase and its cloud noise from this deflected ambient lookup. Apply the same deflection before marble's nested domain warp. Measure the storm mask from the original `p`. In particular, sample jet blending weights and lane color in the ambience consistently so the belt and its texture bend together. Keep relief shallower and cheaper than the fragment treatment. Storm uplift only needs to follow the moving storm if exterior deflection in the lighting normal creates an obvious mismatch.

For multiple storms, compute each ambient displacement from the original `p` and merge the displacements before normalizing the final sampling direction. A simple option is `normalize(p + Σ(sphere(cᵢ,q_bgᵢ) − p) / max(1, Σsupportᵢ))`, with `supportᵢ = outer_fade * inner_fade` for candidates with nonzero deflection. Apply a chart or angle-displacement bound before the final normalization in overlap cases. Each displacement already contains its strength. Avoid successively moving `p` through each storm, which makes one storm's effect on the background depend on loop order. Process the visible footprint and wake with the original per-storm local coordinates.

### 4.3 Advecting wake detail

Build a narrow downstream region with two broken trails leaving the flanks. For example, start the envelope near the side of the oval, continue it to about three normalized semiaxes downstream and fade to zero over the last half semiaxis. Taper the two wake lobes toward the centerline with distance. Multiply their brightness by `g`, the existing white-trail trait and a coarse streak pattern. For visible passage along the wake, sample a periodic streak pattern using an independently wrapped downstream phase. A suitable starting texture is a smooth noise mask multiplied by `0.5 + 0.5*cos(k_x*x - α_wake + δ)` with bounded brightness. Keep wake masks and phases separate from the storm's coverage. In particular, the downstream tail should never extend the macro ellipse.

Compute `α_wake` only when passage along the trails needs animation beyond the existing advected backdrop. Its rate can be proportional to `|U_relative|/(R_planet*a)` and evaluated with `t_bulk`. Use a seeded scale to set the visual spacing. Phase increases downstream because the sign of the wind has already been applied to `x`. Store the result in `storm_runtime_phases[i].w` if this is implemented. Favor a moving, broken trail over a bright fixed hook around every storm.

## 5. Continuous background advection

Fix background winding explicitly. The storm frame can be verified in isolation before this patch, but cloud color must be continuous across a reset by the time exterior flow is evaluated. A single reduced phase multiplied by a per-pixel arbitrary rate cannot advance each pixel at that rate and remain periodic in that shared phase. An unbounded `f32` phase would lose sampling precision with large time seeks.

### 5.1 Independently wrapped lane samples

Use the existing ten generated signed jet lanes as rotation layers. Fold the current sine shear into each lane at its nominal center latitude. This preserves the signed lane model and the broad transition between lanes, while discretizing the previous continuous extra sine term within a lane. Keep lane perturbations in the weight calculation. Use the existing cap blend as an extra candidate with rate `1.0`.

```text
λ_i = clamp((i - 4)*π/gas_band_frequency, -π/2, π/2)
j_i = generated_jet_speed_multiplier[i] + shear*sin(λ_i*gas_band_frequency + π/2)
B_i = wrap(Ω*j_i*t_bulk)
F_i = wrap(3*Ω*j_i*t_fine_rel)

lane_coord = clamp(λ*gas_band_frequency/π + 4 + seeded_boundary_perturbation, 0, 9)
i0 = floor(lane_coord)
i1 = min(i0+1, 9)
w = smoothstep(0.30, 0.70, fract(lane_coord))
w_cap = smoothstep(0.82, 0.985, abs(direction.z))

ambient = mix(mix(E(i0), E(i1), w), E(cap), w_cap)
```

`E(i)` evaluates a style's ambient color from the deflected lookup after rotating longitude by `−B_i` and applying the existing low-frequency tangent warp. In its fine detail it uses `−F_i` directly. The cap uses angles calculated at a signed multiplier of `1`. At equal rates the candidates agree. At a lane transition, blend evaluated color or scalar fields. Blending angles across `0/τ`, or mixing arbitrary antipodal direction vectors and normalizing, introduces different seams. For the banded style, evaluate ambient band palette and filaments using the same candidate. For marble, the simple implementation evaluates the nested warp within the lane candidate. Apply compositing once after the ambient blend. The existing boundary noise should perturb which lane contributes, while overlap remains smooth.

`gas_flow.x` and `.w` can remain the bulk and fine cap angles. Replace shader multiplications of these phases by `local_jet_rate` with the chosen lane angles. For medium-scale banded detail, replace the normalized blend against a rotated longitude vector with an explicit blend of evaluated noise if wrap or antipodal samples still cause a pinch. Use the selected signed lane rate magnitude for all candidate-specific temporal footprint filters. Across engine light paths and camera LOD, phase remains independent of frame delta. `gas_motion` stays a detail filter input.

### 5.2 Cost and vertex handling

Most fragments should require one lane evaluation. If the secondary or polar weight is exactly zero, skip its noise evaluations, and if it is exactly one, evaluate only that candidate. Interior crossfades can require two ambient evaluations and polar overlap can require three. The expensive case is marble close-up. Compute any direction or coordinate derivatives at a valid scope before branching on per-fragment weights, or pass explicit footprint estimates. Verify shader compilation and absence of derivative artifacts. If a complete ambient color crossfade is expensive, profile first, then share broad latitudinal color work for bands and crossfade the smaller set of moving material fields. A simpler cap drift for marble is a secondary tuning option if the cap overlap is measurable. Keep the continuity guarantee for whatever fields continue to move.

For shallow vertex relief, prefer a single stable body-local broad lookup if matching texture advection would add several vertex noise evaluations. The relief's storm uplift can still use the moving center and radius mask from §2. If matching the bands becomes necessary, blend **evaluated heights and gradients** between active lanes. The current gas relief is presentation-only and strongest at very close range. Compare just below and above the relief LOD before deciding whether the extra work is visible.

## 6. Code insertion, modification and deletion points

### 6.1 Rust presentation and inspection

| File and anchor | Edit |
|---|---|
| [`cloud_wind.rs`](../../src/presentation/scene/appearance/cloud_wind.rs), `impl CloudWindSpeedMultiplier`, `fine_relative_advection_phase`, and `cloud_wind_phase` | Expose the fine-relative elapsed-time calculation internally so each signed rate can use it before wrapping. Insert `wrapped_phase` and use it for the cap, storm and jet lanes. Keep `cycle` and its continuity offsets. Delete phase-only wrappers after their callers migrate if they become unused. |
| [`surface_features.rs`](../../src/presentation/scene/appearance/surface_features.rs), `generate_surface_features`, storm loop around lines 67–170 | Retain direction, radius, shape and current whiteness draws. Derive any added ripple and eddy seeds separately. Update the comment above `circulation_harmonic` to describe its new use as a rate seed. Separate deterministic storm runtime evaluation into a cohesive `storm_motion.rs` module if the packing, phase and helper tests warrant it. |
| [`surface.rs`](../../src/presentation/scene/appearance/surface.rs), `SurfaceAppearance`, `surface_appearance` | Keep the seed versions separated. Add static profile data only if it is required for an effect or reused by inspection. Update the reported gas appearance version at the accepted review gate. |
| [`appearance/mod.rs`](../../src/presentation/scene/appearance/mod.rs), module and re-export block | Register a new storm-motion module if used. Re-export the minimum needed by `proxy_update.rs` and read-only inspection. Follow repository Rust file-size limits. |
| [`lighting.rs`](../../src/presentation/scene/appearance/lighting.rs), `SolarMappedUniform`, `from_appearance` | Insert storm center and phase arrays immediately after `storm_flow_profiles`. Initialize them for the active gas slots. Update the `jet_speed_profiles` initializer to agree with §5's rate and angle packing when that stage lands. Keep the uniform field order and types identical to WESL. Preserve sRGB-to-linear conversion. |
| [`proxy_update.rs`](../../src/presentation/scene/proxy_update.rs), `update_body_proxies`, around lines 102–155 | Compute each final storm and lane phase using the shared helper after obtaining body radius, sandbox time and wind state. Fill only gas material motion data. Include the new arrays in both the equality guard and the uniform writes. Keep the existing per-body update, material handles and frame-delta filters. |
| [`inspection.rs`](../../src/presentation/remote/inspection.rs), `storm_features_body_local` array around line 68 | Keep seeded `unit_direction`, `angular_radius_rad` and existing fields. Add `current_unit_direction`, `signed_drift_multiplier`, and the current core/collar/edge phases when available. Optionally include ambient and relative wind at the center. Use the shared evaluator with the live sandbox clock, wind state and body radius. Existing scenarios can continue using the seeded fields. |
| [`gas_palette.rs`](../../src/presentation/scene/appearance/gas_palette.rs), `derive_gas_storm_color`, and [`gas_giant.rs`](../../src/presentation/scene/appearance/gas_giant.rs), `generate_gas_giant_palette` | Palette stage only. Select a family and primary anchor, then generate support tones if shader-derived tones prove insufficient. The old discarded storm ramp in `gas_giant.rs` still consumes draws. Retain that draw sequence or explicitly remap it before removing the discarded path. Preserve authored `storm_color_srgb` as the primary anchor. |

### 6.2 WESL surface shader

All anchors below refer to [solar_mapped_material.wesl](../../assets/shaders/solar_mapped_material.wesl). A single shader file is enough for the first patch. Extract gas-specific code only if the project uses a compatible shader module import path and that split makes ownership easier to follow.

| Anchor | Operation |
|---|---|
| `struct SolarMappedLighting`, around line 20 | Insert `storm_runtime_centers` and `storm_runtime_phases` alongside the Rust fields. Update the packed jet field interpretation when fixing ambient phases. |
| Before `gas_temporal_detail_visibility`, around line 496, or near the existing gas geometry helpers | Insert small projection, inverse-projection, normalized 2D rotation, edge and storm coverage functions. Keep mask geometry callable from both vertex and fragment stages. Put texture filtering and color sampling in fragment-only functions. |
| `advect_gas_direction`, around line 236 | Refactor into lane selection and a single-lane direction lookup. Reuse the tangent noise warp after rotating with the selected final angle. Extract pure latitude/longitude helpers if both vertex and fragment still need them. Remove `longitude - flow.x * jet_rate` and the return of one synthesized rate as a proxy for all sampled cloud colors. |
| `marbled_gas_cloud_height_and_gradient`, around line 299, and `gas_cloud_height_and_gradient`, around line 335 | Pull the duplicated storm uplift out of the background-height functions. In `surface_height_and_gradient` around line 394, evaluate relief background according to §5.2 and add compact uplift using the moving center and pre-advection geometry. Derive a smooth gradient at the uplift boundary or use a compatible approximation and verify normals. Keep height, relief fade and lighting-normal code separate from fragment color. |
| `apply_gas_storm_flow`, around lines 507–564 | Delete the sequential position blend and its two callers once storm geometry uses the original sphere direction. The local rotation helper handles the interior. The exterior helper will produce a separate, compact warp for the background. |
| `marbled_gas_surface_color`, around lines 594–756 | Rename or extract as a marble ambient evaluator. Preserve the nested noise, style-specific cloud color and detail LOD. Use the selected fine angle directly in the detail branch. Delete the storm tint, wake and white-core loop around lines 682–753 once the shared storm compositor is in place. |
| Gas branches inside `procedural_surface_color`, around lines 772–1375 | Create one gas dispatch that starts with the original `local_direction`. Select the style inside ambient evaluation. Extract banded ambient work into a callable evaluator. Delete storm-only accumulator variables and the full banded storm loop around lines 1040–1217. Remove the `storm_phase_warp` term from band phase and the `storm_flow`/`storm_activity` terms in background cells, mottling and close grain. Keep ambient band noise, palette interpolation and polar color. Remove local tint, rim, wake, white-cloud and late major tint passes around lines 1319–1375 after compositing moves to the common path. |
| `procedural_surface_color` return and `fragment`, around lines 1425–1468 | Apply the common illumination multiplier to composited color once. Preserve PBR input, post-processing and render path selection. The current gas material uses the forward path. Record deferred verification separately if exercised. |

Suggested fragment call shape, with the outline and ambient helpers kept distinct. This is WESL-shaped integration pseudocode. Names and signatures are proposed, and the details are specified above.

```wgsl
fn gas_surface_color(base_color: vec3<f32>, body_direction: vec3<f32>) -> vec3<f32> {
    let p = normalize(body_direction);
    let ambient_direction = gas_background_direction(p);
    let ambient = gas_ambient_color(base_color, ambient_direction);
    var color = composite_gas_wakes(ambient, p);

    // Slot zero has highest priority. Geometry always uses p.
    let count = min(u32(solar_mapped_lighting.noise_offset.w), 8u);
    for (var next = count; next > 0u; next = next - 1u) {
        let i = next - 1u;
        let sample = sample_storm_geometry(p, i);
        if sample.coverage > 0.0 {
            let storm = evaluate_storm_material(sample, i, ambient);
            color = mix(color, storm.rgb, sample.coverage * storm.opacity);
        }
    }
    return color;
}
```

Use live, bounded loops with early support rejection. The pseudocode shows where the three kinds of sampling happen. If profiling identifies repeated storm geometry as significant, reuse the already calculated candidate data where that reduces work. Keep texture footprint derivatives out of branches reached divergently by adjacent fragments. For the first flat mask use the fixed-width coverage specified in §3.1 to avoid introducing a derivative dependency in the shared geometry.

## 7. Implementation sequence and review gates

### Step 0 — Fix the review fixtures

1. Confirm the current commit and appearance version. Inspect the built-in seed-42 Jovian showcase with [m15-appearance-gas.json](../../scenarios/m15-appearance-gas.json). The guaranteed major storm is keyed by seed and stable body path. Read `game.inspect` to confirm the body ID and flag rather than assuming every regenerated seed-42 config gives that body.
2. Establish a second fixture with the same appearance inputs but with `gas_giant_appearance.marbled_style_probability` set to `1.0` through the typed regeneration action. Use `0.0` to force bands. Inspect body IDs, generated storm counts, palettes and profile before comparing. Save equivalent scenario inputs when implementation starts. The [appearance-controls scenario](../../scenarios/m15-gas-appearance-controls.json) shows how to set appearance overrides.
3. Use the [capture handbook](../capture-handbook.md) before any capture setup. Capture a reference sequence for the chosen seed, body and `W` state. Include a full disk for size and one fixed camera detail sequence for movement. Record a baseline frame-time workload if the hardware is available.

### Step 1 — Stable footprint and current colors

1. Add the signed phase helper and per-storm runtime uniform fields in Rust and WESL. Initially use the drift angle and center, then add interior phases as their consumers land. Confirm the local-axis convention at `t=0` and with positive and negative rates.
2. Insert projection, ellipse and coverage functions. At first use `r_edge=1` and a flat, current-color fill. Use one shared compositor for both styles. Remove the old positional storm warp and both old tint paths together so the old coverage cannot leak through the test.
3. Check the full-disk mask and a storm-following time sequence. Check strong shear, a large aspect ratio, the planet longitude seam and the antipode. Compare the centered mask at times on either side of the old bulk wrap even if the background still jumps at this step.
4. Add the bounded edge ripple and verify its footprint. Keep the normal stable at close LOD by aligning uplift to the moving center, or temporarily omit just the legacy storm uplift until it can use the new geometry.

**Gate** — The same storm remains one closed footprint over time on both styles. The fill and border motion are visible enough to judge at full-disk and detail scales. The filled region does not inherit stretched belts. Place, shape and scale remain reproducible on regeneration.

### Step 2 — Continuous lane and fine phases

1. Compute lane rates from seeded traits. Evaluate `B_i`, `F_i` and cap phases from absolute time. Wire lane angles into both ambient branches. Remove every consumer that multiplies a wrapped bulk or fine angle by a noninteger rate.
2. Blend evaluated ambient layers over lane and cap transitions. Compare static time zero, independent lane wraps, a fine-phase wrap, `W` changes at nonzero time and forward/backward time seeks. A close image pair at a spanning angle can distinguish a texture reset from ordinary rapid turnover.
3. Verify cold planets retain subtle bands, marble retains the distinct nested pattern, and retrograde motion remains visible on appropriate lanes. Profile before and after at full disk and close-up, especially for marble at lane boundaries.

**Gate** — A phase reset creates no visible discontinuity. A paused frame survives a multiplier change and a seek back to the same time and wind state. The two styles remain recognizable and the ambient cost is measured where hardware permits.

### Step 3 — Internal circulation and material

1. Switch the current-color fill to the core and collar material. Use two actual per-storm angular phases and blend texture samples through the collar support. Tune broad structure with fine noise disabled first.
2. Add seeded interior eddies and sparse broken clouds. Confirm the eddies travel with the storm and remain inside the footprint. Add fine filtered noise only where the detail remains visible during motion.
3. Composite the transition with the local ambient color. Judge the interior, edge and pale accents under the same lighting conditions. Verify one ordinary storm and a major storm on each style.

**Gate** — The storm is visually distinct by structure and hue. The collar and core move at distinct rates, the small cloud structures persist enough to follow, and the edge remains legible without a bright contour around the entire ellipse.

### Step 4 — Exterior gas flow and wakes

1. Share the ambient rate evaluation with storm drift. Compute `U_relative` and add the compact background remap before the ambient branch split. Test it with a latitude stripe on bands and a broad vein on marble.
2. Verify both signs of relative wind, weak wind, oppositely signed neighboring lanes and overlapping support. Check that ambient appearance tends smoothly to the original field with distance. The interior outline should agree with the belt or vein curvature at the interface.
3. Add sparse downstream streaks in the exterior compositor. Confirm that wake placement responds to wind relative to the storm and fades for low relative speed. Add a wake phase only if fixed-time frames show an unnaturally stationary trail. Keep a full-disk capture for the macro relationship and a closer sequence for motion.

**Gate** — Ambient material splits and follows the storm's flanks, then rejoins the local background downstream. A tail reads as exterior cloud material. The same outline survives with exterior effects enabled.

### Step 5 — Palette variation and final review

1. Review motion and flow before changing generation. Try the family targets in §8 through `storm_color_srgb` first. Give one major storm a strong primary color and test quieter ordinary storms on the same body. Check light and dark palettes under the same exposure.
2. Introduce only the family selection and color roles that improve the approved examples. Maintain stable draws for existing geometry and background traits. Keep the transition tied to the sampled surrounding color and tune the pale-white contribution independently.
3. Complete the verification matrix, record resulting changes and performance in [M1.5 milestone notes](../milestones/M1.5.md), and review seeded comparisons with the owner. Leave additional atmospheric behavior for a separate scope decision.

## 8. Palette targets

These are starting sRGB swatches. Supporting tones are candidates to derive from the primary and planet palette before allocating more shader data. The transition examples assume the ambient color suggested by each row. Use the actual ambient neighborhood in the shader. Tune values in the rendered scene with exposure fixed.

| Planet palette | Primary storm | Supporting folds and filaments | Transition and sparse pale clouds |
|---|---|---|---|
| Cream and ochre | Brick red `#B25136` | Burnt orange `#C4774E`, deeper rust `#783A2C` | Dusty peach into tan, ivory `#F2E8D5` |
| Deep blue | Indigo `#2E426F` or blue-green `#20686B` | Slate blue `#506E92`, muted cyan `#65999D` | Cyan-gray into blue, icy white `#E6F1F3` |
| Blue with a pale storm | Pearl white `#E8EFF3` | Blue-gray `#A8C1D2`, shaded steel `#6B88A6` | Glacial blue into ambient, small near-white highlights |
| Silver and gray | Charcoal `#35373A` or near-black `#202124` | Graphite `#565A60`, ash `#81848A` | Silver-gray into ambient, fine off-white strands |
| Honey and sand | Caramel `#96582C` or copper `#A65D3C` | Amber `#BD8449`, umber `#6E492D` | Pale gold into sand, cream `#F2E4BC` |
| Mint and teal | Jade `#236553` | Sea green `#4D8977`, deep pine `#244C44` | Pale aqua into teal, frost white `#DDF1EB` |
| Lavender and plum | Aubergine `#582F56` | Dusty mauve `#976C8D`, deep violet `#422646` | Lilac-gray into ambient, pearl `#ECE5EE` |

For low-whimsy generation, favor nearby hues and a strong enough value or chroma difference to read on the actual local palette. Keep a neutral branch for very low chroma and vary the value there. Let cool families occasionally sample a pale primary. For a pale primary, darker interior lines provide much of the structure and white accent brightness should have a narrower range. Higher whimsy can widen hue and value choices while retaining the same primary, support and transition roles. Try the anchor and mix weights under direct light and neutral debug fill before changing the initial family thresholds.

## 9. Verification and performance record

### 9.1 Deterministic checks

Add targeted tests at the helpers that own the math. Rust can test the CPU phases and center evaluator. For shader geometry, use a small deterministic fixture or diagnostic mask to compare the implemented equation against the numerical expectations below. Keep CPU-side duplicates limited to reference checks.

| Check | Expected result |
|---|---|
| `wrapped_phase` at zero, positive and negative rates | Sine and cosine are continuous across the rate's own period. Zero rate retains its offset. Signed rates move in the intended direction. |
| Elapsed time and multiplier | A seek to the same time with the same effective wind offsets yields the same center and phases. Two evaluations immediately before and after a `W` cycle at the same time agree at both bulk and fine rates. Large finite elapsed times produce finite inputs. |
| Storm center and sphere projection | Center is unit length. `c(t).z` equals `c₀.z` to tolerance. Projection and inverse agree inside support. Center, longitude seam and opposite hemisphere produce finite expected results. Coverage is zero at the antipode. |
| Edge area and extent | Sample angular spokes across a set of edge phases. For the suggested profile, the normalized radius deviates by less than `0.10` and normalized-chart coverage at the 50% boundary has an area within `2%` of the base ellipse. Evaluate exact spherical area separately if needed. |
| Texture circulation | `length(Rot(α)q)` equals `length(q)` within floating-point tolerance. The sampled flat mask is identical with core and collar motion enabled at a fixed edge phase. |
| Warp support and sign | Cases with zero relative wind or beyond support reproduce the ambient direction. At full relative wind the circular reference has constant transverse streamline label along its boundary. Reversing relative wind flips the wake side. Overlapping support stays finite and independent of accumulation order within floating-point tolerance. |
| Determinism | Same seed, body ID, settings and appearance version give the same static traits. Style selection changes the ambient field while the storm inputs match in equivalent scenarios. |

### 9.2 Visual matrix and evidence

Use the [capture handbook](../capture-handbook.md) and [command reference](../command-control.md), and use the shared `game.action` path for time, camera, lighting and edits. `game.describe` lists `cycle_cloud_wind_speed_multiplier` and `cycle_simulation_speed`. Use independent run metadata for any sequence that cycles `W`, since the current speed alone does not describe its accumulated phase offsets.

- **Shape** — One major and one ordinary storm across both background styles. Include one nearly circular and one elongated storm. Capture the full disk with margin and the storm near the visible disk center to avoid confusing limb foreshortening with shape change. Compare centered outlines after one and several bulk periods, and with strong positive-to-negative lane shear.
- **Motion** — Pause at fixed explicit times just before and after a cap, noninteger jet-lane and fine-angle wrap at `W×1`. Choose each wrap from its own rate. For a phase `ω*t + θ₀`, solve `t=(N*τ-θ₀)/ω` with a suitable integer `N`, then use a small offset on both sides. Use both close samples and larger intervals so small changes and a sudden jump are distinguishable. Repeat at an accelerated `W` setting and seek back. If a test freezes physical spin for a fixed-camera sequence through `set_body_spin`, record that edit and re-read appearance and wind speed before calculating sample times. Wind generation uses the body's spin rate.
- **Exterior flow** — Include a band edge and a broad marble vein that intersect the deflection region. Show both wind directions, a weak-relative-wind case, an overlap, and a strong shear case. Paired frames at one verified pose should show material passing along the flanks and trails progressing downstream. At normal grazing or close zoom check the relief for an offset between the storm color and its lighting cues.
- **Color** — Review warm, blue and gray samples and at least one authored color override. Include naturally lit full-disk views and close detail. If neutral debug fill is needed, label it as such and restore the previous setting. Verify that the pale details and main hue are both readable and that the outer transition picks up the local cloud color.
- **Reproduction** — Keep seed, generation settings, stable body ID, appearance version, sandbox seconds, `T` and `W` history, viewport, camera pose, lighting, renderer path and GPU settings with the evidence. Save before/after frames at equivalent poses and capture intervals. Keep the profile names and the actual generated inputs in the record.

For each visual capture, wait for shared action completion and the final camera pose. Read the moving center from `game.inspect`. Verify the camera toward the visible side by taking the dot product of the planet-to-camera direction with the storm's outward direction transformed by analytic body spin. Also verify the light direction and disk framing. A storm-following sequence can change camera pose to compare morphology. Use a separate fixed-pose sequence with short intervals to judge movement and avoid mistaking a camera pan for flow.

### 9.3 Repository and GPU checks

Check affected Rust file sizes before and after implementation. Run the relevant pinned commands from the repository root.

```powershell
cargo fmt --all --check
cargo check --all-targets --features dev-control --locked
cargo test --features dev-control --locked
cargo clippy --all-targets --features dev-control --locked
git diff --check
```

For graphics verification, follow the repository's GUI notice and capture procedure. Run the release app with `cargo run --release --features dev-control -- --control-http` and confirm shader loading in both styles. A CPU build alone does not establish runtime WESL validity. Use the reference Radeon 780M where available, a fixed resolution and comparable camera setups. Record available GPU and CPU frame-time evidence for full disk, detail, marble lane overlap, and the maximum active storm workload. Separate capture overhead from the steady-state measurement. The lane crossfade can duplicate background noise evaluations near transitions, and a large visible storm can make the local texture cost significant. Record observed values before making a performance claim.

The review is complete when the seeded fixtures show a stable, identifiable outline, readable interior motion, and believable ambient deflection in both styles. Include any unverified visual or performance cases in the milestone notes.
