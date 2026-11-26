# Pre-M1.4 — Adaptive display scale and object-aware zoom

**Status:** Implementation complete; initial GUI review and tuning pending.

## Decisions

- Scale blending depends only on camera distance, including when no body is selected. `S` cycles Adaptive, Presentation and Physical modes.
- Adaptive mode uses ten logarithmic zoom waypoints from 180 to 16 display units and tops out at a 90% physical blend, leaving mild exaggeration at closest zoom. Smooth interpolation and temporal easing bridge the waypoints; values remain provisional for visual tuning.
- In Adaptive mode, bodies near the view center keep more of their presentation radius while orbit distances and off-center bodies transition toward physical scale. A smooth screen-space falloff avoids switching the radius hold on a single exact center-ray hit. A focused planet and its moons retain presentation radii and local orbital spacing; a focused moon is framed together with its parent using the moon orbit's apoapsis envelope.
- Physical scale maps 10 billion metres to one display unit. Rendered radii use a 1.05 multiplier for slight visibility; authoritative physical values are unchanged. Presentation radii and the existing compressed orbit mapping remain the far-view endpoint.
- Zoom framing targets a maximum full-diameter viewport fraction of 30% for stars, gas giants and Earth-radius rocky bodies. Rocky bodies no larger than 0.2 Earth-radius, including Pluto-sized worlds, may fill up to 85%, with a smooth size transition between those limits.
- Dolly movement stops before intersecting any rendered body. Panning sweeps the camera against the same body spheres and slides along a contacted surface. The collision boundary adds a small margin to each render radius. Overview panning stores the target as a fraction of the current system envelope, so it remains bounded and follows scale changes proportionally. Focused panning is bounded relative to the followed body.
- Framing uses the perspective projection directly: for a sphere of radius `r`, target vertical viewport fraction `f`, and half vertical field of view `a`, camera distance is `r / (f × tan(a))`.

## Scope delivered

- Added Adaptive, Presentation and Physical scale modes and zoom-distance blending.
- Added smooth local radius preservation near screen center, independent of selection.
- Focused moons now frame the parent and moon orbit together; their zoom-in limit still uses the selected moon's own radius. In Adaptive mode, focusing a planet also preserves its moons' presentation radii and local orbital spacing.
- Applied the same blended mapping to animated orbits, orbit paths and body radii, without modifying domain positions or sizes.
- Added size-aware zoom limits, body collision handling for camera dolly and pan, and tighter camera near/far planes for close views.
- Reduced mouse pan sensitivity. Bound overview panning to the recursively computed apoapsis envelope and track its target proportionally as the scale changes. This avoids camera-target discontinuities and keeps the camera within the envelope. Focused panning remains anchored to the selected body and scales with camera distance.
- Reduced global ambient fill and extended the star point light's range across the physical-scale system.
- Updated the README controls and milestone record.

## Verification and risks

- `cargo fmt --all -- --check`, `cargo check --all-targets --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass for these camera fixes. No test suite or GUI was run in this turn.
- The latest pan/orbit and adaptive-focus fixes have not received GUI review. Scale waypoints, moon-parent framing, collision feel and physical-scale depth precision still need visual review.
- Orbit guide strips are emitted dynamically at 64 segments per orbit. This is bounded by the current prototype system size (at most 29 bodies), but has not been benchmarked.
- The renderer still uses `f32` world coordinates. At physical system distances, small-body coordinates may lose visible precision; inspect this before considering coordinate rebasing.
