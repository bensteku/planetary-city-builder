# Ring particle spoke artifact investigation

## Purpose

This note organizes the current hypotheses for the close-up ring particle jitter and spoke pattern. It records observations that distinguish those hypotheses, practical implementation experiments, and the result each experiment would support. The hypotheses are diagnostic leads, not established causes.

No source changes are authorized by this note. Apply a code experiment only after the owner explicitly requests it.

## Current observations

- The artifact appears as alternating thin and thick radial sectors. At close zoom, camera angle affects which area appears stable and which rocks or jitters.
- During a paused camera sweep, particles can quiver. During motion, the same regions create a pattern with the camera held still.
- The 4096-sector mesh experiment made the stripes finer and the moving-time jitter much worse. The mesh was returned to 512 sectors, with alternating triangle diagonals. The visual result of the diagonal change is not yet recorded.
- Reconstructing the ring coordinate with a fragment ray-plane intersection produced no visible change.
- Computing particle offsets relative to the containing cell produced no visible change.
- Reordering camera and vertex subtraction in the projection calculation produced no visible change.

The unchanged result from the ray-plane experiment weakens a hypothesis based only on interpolated material UVs. The increased jitter after changing sector count indicates that the mesh or its projection may still contribute, but the result does not isolate sector width from other triangle effects.

## Investigation order

### 1. Check whether camera-dependent motion filtering shifts particle positions

**Hypothesis.** The renderer estimates screen-space ring width from the ring center's camera depth. That estimate changes as the camera rotates around a moon. It feeds `screen_motion_visibility` and then `differential_motion_weight`. The shader multiplies its orbital phase and differential phase gradient by that weight. A changing weight can therefore move the sampled particle field while sandbox time is paused.

**Read-only procedure.** At a camera pose that shows the artifact, pause simulation and sweep the camera slowly through the angle change that makes a spoke become stable. Record `ring_presentation.screen_motion_visibility`, `ring_presentation.phase_table_quality`, and `ring_presentation.differential_motion_weight` from `game.inspect` at the stable and jittering poses. Keep the moon and zoom fixed as much as possible.

**Expected outcomes.** If the differential motion weight changes with the rocking, camera-dependent advection contributes to the visual movement. If all three values remain constant while the artifact changes, this path is unlikely to explain the paused jitter. A changing weight predicts a field shift that varies with ring radius because the radial phase offsets differ. It does not by itself predict alternating adjacent sectors at the same radius.

**Possible code experiment.** Only if inspection shows correlation, temporarily hold the differential-motion weight constant while preserving the rigid reference phase. Compare the same paused camera sweep. If rocking stops, trace the width estimate and its `depth <= 0` behavior in `projected_size_pixels`. If the rocking remains, restore normal weighting and move to the geometry and shading checks below.

**Relevant code.** `src/presentation/scene/ring_visuals.rs` computes projected width and the motion weights. `assets/shaders/ring_material.wesl` applies those weights to `phase` and `differential_phase_gradient`.

### 2. Compare particle silhouette movement with shading movement

**Hypothesis.** The particle mask may remain fixed while the virtual particle normals, view direction, or lighting make bright and dark sides appear to rock. The shader uses a camera-relative clip position, while its `world_position` varying is built through Bevy's mesh transform. That gives the rasterizer two position paths that can diverge at close scale.

**Read-only procedure.** Pause time and follow a recognizable gap or particle through the angle change. Track the particle edge or centroid separately from the bright and dark regions on its surface. Note whether the gap and both edges move together, or whether the outline stays in place while the shading changes.

**Expected outcomes.** If outlines and gaps move together, investigate projected coordinates and triangle boundaries. If outlines stay registered while only the bright side changes, investigate `world_position`, view direction, normal transformation, and the virtual-normal lighting path.

**Possible code experiment.** If the silhouette stays still, add a temporary diagnostic shader mode that displays particle coverage as flat unlit white over black. This isolates the mask from the virtual normal and PBR lighting. If the rocking disappears, compare the two position paths used for clip projection and PBR shading. If it remains, the cause is upstream of lighting.

**Relevant code.** `assets/shaders/ring_material.wesl` writes clip position in `vertex`, then derives grain coverage and virtual normals in `ring_particle_field` and the fragment entry point.

### 3. Test the long radial triangle hypothesis

**Hypothesis.** Each annulus triangle spans from the inner rim to the outer rim. At shallow camera angles, those long triangles can have a wide range of camera depths. A camera-dependent projection or interpolation error could then create a seam whose behavior changes as a moon crosses the triangles. The 4096-sector trial narrowed sectors circumferentially but left every triangle's radial span unchanged.

**Read-only procedure.** Pause time at a patch that shows the artifact. Compare a nearly top-down view with views looking along the ring radius and along the moon's direction of travel. Observe whether the seam strengthens at the shallow view and whether the stable and jittering areas line up with triangle boundaries.

**Possible code experiment.** Keep the 512 angular sectors and their current alternating diagonals. Add radial subdivisions to each sector, initially eight equal intervals in the shader's remapped radial coordinate. Each interval becomes a quad split into two triangles. Keep geometry, UVs, phase, particle seeds, and camera framing identical to the current build.

**Expected outcomes.** If the artifact is driven by errors that accumulate across the full radial span, shorter triangles should reduce the seam width or movement. If the pattern is unchanged in size and behavior, radial triangle length is a weak explanation. If it changes only with camera angle but not with radial subdivisions, investigate the projection and depth calculations directly.

**Relevant code.** `src/presentation/scene/geometry/ring_mesh.rs` creates the two-radius carrier and triangle indices. The vertex shader remaps the radial coordinate and projects the ring vertices in `assets/shaders/ring_material.wesl`.

### 4. Check for a shader and telemetry particle-size mismatch

**Hypothesis.** The shader computes tier distance using `max(particle_size_display, 0.0001)`. CPU telemetry divides by the actual particle diameter without that floor. When the diameter falls below the floor, the GPU selects finer tiers at a different camera distance than `game.inspect` reports. The floor is 0.0001 display units, or 1,000,000 metres with the current 10,000,000,000 metres per display unit scale.

**Read-only procedure.** At the affected zoom, compare the inspected parent particle diameter, tier weights, patch distance, and reported motion weights. Determine whether the diameter is near or below 0.0001 display units. Compare the reported active tier with the visible particle size and the shader's tier thresholds.

**Possible code experiment.** If the floor is active, make the CPU and shader use the same effective diameter for tier selection. Keep the denominator floor only where division safety requires it, and expose the effective value through inspection. Compare the transition boundary as the camera moves radially toward and away from the moon.

**Expected outcomes.** A corrected tier boundary should make the visible particle size and inspected tier agree and may confine jitter to the expected close patch. It should not remove a seam fixed to triangle edges. If the floor is inactive, discard this hypothesis for the current scene.

**Relevant code.** The shader's distance calculation and tier selection are in `assets/shaders/ring_material.wesl`. CPU tier metrics are in `src/presentation/scene/ring_visuals.rs`. The display scale is defined in `src/presentation/display_scale.rs`.

### 5. Use the alternating-diagonal result to localize triangle effects

**Hypothesis.** A sector's internal diagonal can affect interpolation and camera projection independently of the radial sector edges. Alternating diagonals should disrupt a pattern tied to the repeated diagonal.

**Read-only procedure.** With time paused, inspect a fixed camera pose and then sweep across the same material patch. Compare the seam locations to the alternating diagonal pattern. Repeat with the camera turned around the moon while keeping the observed gap in view.

**Expected outcomes.** If the seam moves or alternates with the diagonal, the internal triangle split contributes. If the seam continues along every sector regardless of diagonal, focus on shared radial edges, full radial triangle length, or a phase/lighting path. The current build already has alternating diagonals, so this is a visual evaluation step rather than a new edit.

## Interpreting the combined results

- A changing `differential_motion_weight` with stationary simulation points to camera-dependent material advection.
- Fixed silhouettes with moving highlights point to shading or view-position inputs.
- Moving silhouettes that follow triangle edges point to mesh projection or interpolation.
- A seam that responds to radial subdivisions points to the long triangle span.
- A mismatch between inspected tier and visible particle scale points to the shader/CPU diameter floor.
- A seam that ignores camera angle, triangle edges, phase weights, and particle tier changes calls for a dedicated diagnostic shader view that exposes cell IDs, coverage, or phase as flat colors.

Change one factor per experiment. Keep the seed, simulation time, moon position, camera path, zoom, and resolution fixed when comparing results. Record the observed result before applying the next code experiment.
