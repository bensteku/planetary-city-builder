# Scale-robust stellar-system rendering and distant objects

**Status:** Steps 1 through 4 are implemented; Steps 5 through 8 remain planned. The 3 pc extent remains a documentation and test target, not a code limit.

## 1. Problem

### 1.1 Physical-scale renderer

The generator can create wide binary and hierarchical triple systems. Their stars and planets may be separated by tens or hundreds of thousands of AU. The current presentation state keeps physical positions as `DVec3`, but also builds system-wide physical display positions as `Vec3`. At physical scale, absolute coordinates therefore become large before reaching Bevy's `f32` transforms and orbit-guide geometry. The resulting spacing between representable values can approach or exceed the size of stellar surfaces and small bodies. Bodies and orbit guides then deform, fragment or show isolated geometry.

This is a coordinate precision failure, separate from ordinary perspective limits. A camera-relative renderer can preserve precise nearby geometry; it cannot make a single view show a parsec-scale system and resolve kilometre-scale moons at once. The latter is a screen-space visibility problem and needs compact object representations.

The existing small-body local view already demonstrates the relevant operation: subtract two `DVec3` positions before converting the difference into `f32`. That frame is currently specific to minor-moon close-ups. The system renderer needs the same principle around a camera or view anchor for every physical-scale view and every rendered system object.

### 1.2 Distant and subpixel objects

At a distance, a planet or moon can be smaller than one pixel even when its physical position is represented accurately. Meshes then vanish, shimmer or compete for the same pixel. The existing unresolved-body cue helps non-star bodies whose reflected light is strong enough, but it is a cross-shaped gizmo emitted independently for each body. Stars are explicitly excluded, so a distant binary can lose both visible stellar disks without gaining a useful combined light cue.

The current marker evaluator also performs per-star phase and lighting calculations before checking whether a body's projected size can qualify for a marker. With many small moons, most of that work can be ruled out sooner. Overlapping unresolved objects need a defined pixel-combination rule as well: selecting one arbitrary winner loses visible light and can make a group flicker as its ordering changes.

## 2. Chosen approach

### 2.1 Coordinate and renderer contract

**DECIDED direction:** Keep authoritative stellar-system coordinates in high precision and create camera-relative render coordinates by subtracting a high-precision render origin before narrowing to `f32`. A dedicated hierarchical renderer is not needed for this bounded stellar-system problem. Existing orbital frames and barycentres remain part of the world model and are not a substitute for render-origin rebasing.

Use the system barycentre as the stable system-local physical origin. Store/evaluate body and orbital-frame positions in that system-local domain. For rendering, choose an origin near the active camera target or focus anchor, compute each physical offset in `f64`, convert metres to physical display units, and only then cast the local offset to `f32`. Express the camera in the same render-local frame. Camera motion or a change of anchor may rebase that frame, but must not change authoritative positions, orbital state, selection or navigation meaning.

The existing physical scale is `10,000,000,000 physical metres per system-scene display unit`. Keep that unit conversion explicit: subtract in physical metres first, divide by the declared metres-per-display-unit factor, then narrow. Do not convert a large absolute coordinate to `f32` and subtract afterward.

Retain Adaptive, Presentation and Physical modes. Their display mapping and exaggeration behavior are presentation policy; they must not rewrite physical state. The new origin should be applied consistently to whichever mapped coordinates are submitted to the renderer. For Physical mode, compute the local offset directly from high-precision physical positions. Other modes may use their existing compressed mapping, but their camera, bodies, orbit paths, lights and picking inputs must share a coherent local frame.

### Coordinate domains and units

| Data | Domain and units | Contract |
|---|---|---|
| Evaluated physical body and orbital-frame positions | System-barycentre-relative physical metres, `DVec3` / `f64` | Derived from analytic parent-relative orbital offsets. Independent of camera and render origin. |
| Mapped presentation positions | System-scene display units, hierarchically composed in `DVec3` / `f64` | Presentation-only output of Adaptive, Presentation or Physical mapping. Physical world positions remain available in `DVec3`; compressed mappings retain their current display policy. Render-local arrays are `Vec3` / `f32`, after subtracting the active origin. |
| Render-local positions | Display units relative to `RenderFrameState.origin_display`, `Vec3` / `f32` | Stored body and frame arrays are local. Physical mapping computes `(position_m - origin_m) / METERS_PER_DISPLAY_UNIT` in `f64`, then narrows. |
| Camera pose | System-scene target in `DVec3` display units, local focus offset and distance in display units, yaw and pitch in radians | The rendered camera subtracts the active origin in `f64` and uses the same local frame as bodies and geometry. Rebasing preserves the system-space navigation target. |

For compressed display modes, derive body, path and camera render positions through the same active mapping and origin policy. Keep physical positions available for lighting and inspection. The physical mapping factor is `10,000,000,000 physical metres per physical display unit`; convert physical offsets in metres before applying it.

**Provisional test envelope, not a code limit:** Current generation-profile supports ([profiles.rs](../../src/universe/model/generation/profiles.rs)) reach at most 200,000 AU for the outer companion and 20,000 AU for the inner pair, with eccentricity up to 0.7. The log-normal semi-major-axis draw is bounded by the resolved range ([random.rs](../../src/universe/generation/random.rs)). Their relative-orbit apastron bounds are 340,000 AU and 34,000 AU. In a hierarchical triple, component barycentric orbits are mass fractions of their relative orbits ([stars.rs](../../src/universe/generation/stars.rs)), so adding those two maxima gives a conservative stellar extent below 374,000 AU, about 1.81 pc from the system barycentre. The largest profile planet-orbit range is 80 AU with eccentricity up to 0.2, or at most 96 AU at apastron; multi-star stability further restricts some placements ([planet_zones.rs](../../src/universe/generation/planet_zones.rs)). This is negligible beside the stellar bound. The 3 pc value leaves margin around current profile defaults and is a practical test target, not a hard renderer or generation boundary.

Do not add a code limit at 3 pc or reject generation settings or physical orbit edits solely because they exceed it. Existing numerical and structural validation still applies. Values beyond this document's test envelope are not promised to render correctly; investigate and extend the tested envelope if a real use case or observed failure warrants it. The broad `MAX_ORBIT_SEMI_MAJOR_AXIS_M` validation guard is not a rendering-support guarantee.

Camera-relative coordinates address numeric precision. They do not promise that a finite perspective view can include every body in a wide system, nor that all bodies retain mesh detail in an overview. Keep camera clipping and depth-buffer behavior as an explicit projection problem. Detail should follow projected size; unresolved objects use the screen-space policy below.

### 2.2 Distant-object presentation

Use a continuous handoff from a resolved mesh to an unresolved point or small billboard as projected size falls below a pixel. Estimate contributions in linear light and combine contributions that occupy a pixel by addition, then apply the renderer's exposure/tone mapping. Do not choose an arbitrary “winner” for coincident projected objects. Treat occultation separately: when projected disks overlap, nearer bodies can suppress the covered portion of farther disks; when they do not overlap, their unresolved flux adds. This preserves the possibility of binary-star eclipses without making unrelated objects in one pixel suppress each other.

For stars, derive the unresolved cue from intrinsic stellar output and distance, tinted by the star's existing temperature-derived color. A simple initial model can use luminosity divided by distance squared with a renderer-tuned visible-band response. This is an appearance model unless a specific spectral response and photometric calibration are defined. Blend the star's resolved emission into the point cue so the handoff does not double brightness or visibly pop.

For non-luminous planets and moons, retain the current reflected-light model as a starting point: generated color as a reflectance proxy, physical star distances and luminosities, phase and projected area. First apply cheap gates: reject non-finite sizes and bodies at or above the unresolved diameter; leave stars to their own emissive path. For a small non-luminous body, compare a cheap conservative upper bound on reflected pixel contribution against the marker threshold before evaluating per-star phase angles and detailed color/lighting. If even the upper bound is negligible, skip the expensive work. Use projected size rather than a fixed world-distance cutoff so the gate works across scale modes and body sizes.

The initial implementation should keep the existing marker thresholds and calibration inspectable, while allowing a softer point appearance to replace the current crossed lines. If multiple point cues land in one pixel or small pixel footprint, accumulate their linear color and intensity in a bounded screen-space representation. Limit occultation work to candidate projected overlaps. Do not add a per-moon lighting solve or unbounded per-pixel lists.

## 3. Implementation guide

### Step 1 — Confirm the coordinate test envelope and invariants

1. Inspect the resolved generation ranges, orbital-frame composition and editable overrides. Confirm the 3 pc test envelope against the maximum generated apastron and planetary offsets.
2. Keep the 3 pc envelope as a documentation and test target derived from current profiles. Do not enforce it against generation settings or editable physical orbits.
3. Write down the coordinate domains and units for physical system positions, mapped presentation positions, render-local positions and camera pose. Keep conversions explicit at their definition sites.
4. Define invariants: world positions are independent of camera origin; all render inputs in a pass use the same origin; subtract before narrowing; rebasing cannot alter simulation, orbit or selection state.

**Acceptance:** The current profile maxima and hierarchical orbit composition fit inside the 3 pc test envelope with planetary offsets included. Coordinate domains, units and rebasing invariants are explicit. No renderer-specific configuration limit is added; values beyond the test envelope remain governed by existing numerical and structural validation only.

### Step 2 — Introduce a high-precision system render origin

1. Add an explicit render-frame state holding the chosen system-local origin and the corresponding camera-local transform.
2. Keep body and orbital-frame physical positions in `DVec3`. Derive camera-relative physical display positions as `(position_m - origin_m) / METERS_PER_DISPLAY_UNIT`, then convert that local result to `Vec3`.
3. Represent navigation target/focus positions so rebasing does not make the camera jump or change what body is selected. Keep any local camera offset separate from its high-precision system anchor where needed.
4. Choose the active focus/aim anchor or camera target on each presentation update, then localize body/frame arrays and the camera against that same origin. This keeps them in one frame without a separate rebase threshold.

**Acceptance:** Translating a generated system's system-local origin while preserving relative positions produces the same local render coordinates and camera view within the chosen floating-point tolerance.

**Implemented:** `PresentationState` now carries a render-frame origin and camera-local transform. Physical positions are localized by subtracting the render origin in `DVec3` metres before dividing by the declared metres-per-display-unit factor. The origin follows a focused minor-body anchor, otherwise the aimed/focus-transition anchor, or the camera target. Navigation targets and camera-aim positions remain in system-scene coordinates. Render-local arrays are shared by camera, navigation, picking, collision, selection, body/ring proxy and orbit-camera consumers; inspection reports both system display positions and render-local positions. Root-relative orbit extents remain independent of the render origin.

**Validation:** Unit checks cover physical-coordinate and camera-transform invariance under large system translations. The owner compiled the game and confirmed the severe Physical-scale rendering distortions are gone; targeted consumer and geometry cases remain part of the later visual audit.

### Step 3 — Migrate all physical-scale render consumers

Update body proxies, camera transforms, navigation/focus, picking, collision checks, selection indicators, parent shadows, stellar lights and other consumers to use the same render-local frame. Audit `display_positions` and similar fields so they cannot silently mix absolute system display coordinates with camera-relative coordinates. Preserve a clear route back to physical `DVec3` values for lighting and inspection.

**Acceptance:** Close views near the primary star, a distant companion, a planet around either star, and a minor moon retain correct relative placement after origin rebases. Picking and focus select the same bodies before and after a rebase.

**Implemented:** Camera, focus, picking rays and candidates, pan/zoom collision, selection indicators, orbit-camera projection, unresolved markers, body/ring proxy transforms, parent shadows, stellar lights and ring-light host positions now use render-local coordinates. Physical shader inputs subtract the physical render origin in `f64`; physical `DVec3` positions remain available for lighting and inspection. Inspection labels system display positions separately from render-local positions. Orbit bounds remain root-relative.

**Validation:** New physical picking and focus-transition tests retain the same selected body and local camera view after large system translations. The owner confirmed the broad Physical-scale render fix in a compiled game. Step 4 will audit orbit paths and other secondary geometry under rebasing.

### Step 4 — Rebuild line and secondary geometry from local/high-precision inputs

Audit orbit-guide sampling, orbital-frame paths, ring geometry, atmospheric layers, corona/loop strands, selection and debug lines. Evaluate orbital offsets in high precision where they are combined with large parent/system positions. Subtract the render origin before producing `f32` vertices or transforms. Keep projected-error-based tessellation and its bounded vertex budget.

**Acceptance:** Wide-system orbit paths remain smooth and attached to their bodies across camera rebases. No rectangular slivers, quantized jumps or isolated geometry appear in the 3 pc test envelope.

**Implemented:** Mapped body and orbital-frame positions now compose hierarchically in `DVec3` display units. Orbit-guide vertices combine each mapped orbital offset with the high-precision parent position, subtract the shared render origin, then narrow to `Vec3`. Projected-error tessellation and its 2,049-vertex bound remain in place. The audit confirmed ring mesh vertices and stellar atmosphere/corona strands are body-local; their proxy transforms use the render-local frame. Ring centers, selection markers, unresolved markers and scene gizmos also consume local positions.

**Validation:** New numerical tests confirm system-translation invariance and preserve sub-unit orbit offsets near the 3 pc display extent. The latest library test run passes all 77 tests. The full suite separately fails `tests/universe_generation.rs` because its seed-42 golden summary says generator v16 while current generation reports v17; the other nine tests in that integration target pass. No universe-generation code or fixture was changed by this implementation. GPU-visible path smoothness and sliver absence have not been independently checked in this step.

### Step 5 — Separate precision from camera clipping and depth range

1. Review the current near/far plane policy for the full Physical-scale overview and close local views. Remove fixed caps that exclude otherwise supported system positions.
2. Choose near/far values based on the active view and visible depth interval. Preserve close-view precision by avoiding an unnecessarily broad depth interval.
3. Check how stars and bodies behind the camera or outside clip space are culled for both meshes and unresolved cues. Keep orbit-line clipping independent from the absolute system extent.
4. If ordinary perspective depth precision is insufficient for the supported views, document the measured failure and compare projection options before introducing a broader rendering change.

**Acceptance:** Physical-scale overview can frame the stellar extent of a fixture within the 3 pc test envelope without clipping it due to a fixed far plane; close-up depth ordering remains stable. A wide-system view may show stars as points and omit planets outside the chosen view. It does not promise planet visibility or close-up detail across the entire system.

**Implemented:** Ordinary views now derive the far plane from the furthest positive camera-forward body extent plus margin, without the previous 10,000-display-unit cap. Bodies behind the camera do not expand that range. Minor-body local views keep their existing local-view far bound. Unresolved-body markers now reject marker points outside the projection's depth interval; body meshes continue to use Bevy frustum culling, and orbit paths keep their projected-depth handling.

**Validation:** Projection tests cover a 3 pc-range forward depth, confirm that bodies behind the camera do not expand the far plane, and check the reverse-Z marker clip interval. The all-targets development-control check and all 77 library tests pass. The full suite’s only failure is the seed-42 generation summary fixture expecting v16 while current generation reports v17. Bevy uses reverse-Z depth, but close-up depth ordering has not shown a measured failure or been visually rechecked here; the existing camera-relative near-plane policy remains unchanged.

### Step 6 — Add cheap unresolved-body gates

1. Return immediately for stars from the reflected-body evaluator; they use the stellar emission path.
2. Reject invalid projected sizes and bodies whose diameter is already at or above the unresolved threshold before any per-star phase or lighting work.
3. For eligible small, non-luminous bodies, compute projected area and a conservative reflected-flux upper bound using a cheap cached or precomputed illumination bound where practical. Skip the detailed star loop when this bound cannot reach the configured marker threshold.
4. Keep the existing phase/color estimate for candidates that survive, and expose counters or inspection values sufficient to verify that the early-outs occur.

**Acceptance:** Large resolved bodies and negligible subpixel moons avoid detailed reflected-marker evaluation. A small, bright/reflective candidate can still become visible, and the marker remains stable through the mesh-to-point transition.

### Step 7 — Add intrinsic stellar point cues and pixel accumulation

1. Project each unresolved star into screen space. Estimate its visible cue from luminosity, distance and its existing stellar color, with finite clamps for extreme generated values.
2. Fade resolved stellar emission and point emission across a narrow size interval, preserving approximately continuous total brightness.
3. Aggregate unresolved contributions in linear color and intensity for each covered pixel or bounded pixel footprint. Add light from separate sources; evaluate disk overlap and depth only for potential occultations.
4. Apply display exposure and tone mapping after accumulation. Keep the implementation bounded by the viewport and visible-candidate count.
5. Add the reflected planet/moon cues to the same accumulation path so coincident cues blend consistently, while preserving their separate illumination calculation.

**Acceptance:** A distant single star remains visible as a stable point; close binary stars combine in color/brightness when unresolved and separate as the camera approaches; projected stellar overlap produces a plausible eclipse; coincident non-luminous cues do not flicker based on entity iteration order.

### Step 8 — Validate supported scales and performance

Use deterministic compact, wide binary and hierarchical triple fixtures, including systems near the chosen envelope. Check Physical, Presentation and Adaptive modes; close-ups around different stars; and views where stars, planets and moons cross the subpixel threshold. Verify camera-origin translation invariance and inspect numerical values through the data-query API. Measure the additional per-frame work for projection, candidate aggregation and overlap tests in a release build before claiming performance improvement.

Visual captures require explicit authorization for the current turn and must use the documented `game.capture` workflow. Headless numeric and generation checks do not require a capture. Report visual behavior separately from numeric and performance evidence.

## 4. Risks and boundaries

- **System extent and configurable generation:** the 3 pc test envelope is derived from current profile defaults, not enforced in code. Manual overrides can exceed it, and rendering beyond the tested envelope is not guaranteed. Revisit the envelope in response to a concrete use case or observed failure.
- **Depth precision:** camera-relative positions do not by themselves fix z-buffer precision. Near/far tuning must be evaluated separately.
- **Lighting calibration:** bolometric stellar luminosity is not the same as visible-band pixel flux. A renderer-tuned spectral response can look consistent without claiming physical photometry.
- **Occultation cost:** overlap checks grow with candidate count if implemented naively. Use screen-space bins or another bounded candidate structure, and test only overlapping projected disks.
- **Visual continuity:** a mesh and point cue can double-count emission during handoff. Tune in linear light and inspect the transition at several body sizes and colors.
- **Representation scope:** this plan covers stellar-system coordinates and distant system bodies. It does not define galaxy-scale rendering or a universal hierarchy for unrelated spatial domains.
