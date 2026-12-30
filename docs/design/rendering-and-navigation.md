# Rendering and navigation

## 7. Rendering, navigation and spatial precision

### 7.1 Separate domains, coherent world

| Domain | Presentation |
|---|---|
| Interstellar | Star registry, spatial map, selection and transition targets |
| Stellar system | Stars, orbits, bodies, later spacecraft and trade overlays |
| Planetary/orbital | Body close-up, surface appearance, later atmosphere, clouds, geography and city overlays |
| Local surface | Detailed terrain, buildings, infrastructure, vegetation and activity |

These are presentation domains, not separate incompatible worlds. Store persistent world truth independently; extract or derive the renderable data each domain needs. No obligation to keep all scenes resident or use one universal transform hierarchy.

Camera behavior may change with context (system navigation, orbiting a selected body, local terrain navigation). Smoothness can be achieved with scripted blends, target-relative transforms, deliberate camera motion and atmospheric masking rather than geometric continuity. Loading and streaming need fallback representations.

### 7.2 Coordinates

Do not attempt to represent light-years, planetary radii and street-level geometry in a single ordinary f32 world space. Keep physical and geographic coordinates in suitable high-precision or hierarchical representations. Render using camera-relative, body-relative or local-origin f32 coordinates where appropriate. Subtract high-precision positions before narrowing to f32, not afterward.

By M3, define a stable mapping from a planet-relative surface address to its local construction/render coordinates. Addressing must not change when the camera origin moves, a tile's LOD changes or a chunk is promoted. Local Cartesian frames are useful for construction; account for curvature and projection distortion when regions grow or connect. Exact coordinate types, ellipsoid/sphere assumptions and rebase policy are **OPEN**.

### 7.3 Visual LOD and cached cities

Use whatever visual shortcuts sell the intended experience within budget: texture-based spheres, normal maps, hierarchical terrain, instanced vegetation, simplified buildings, impostors, cached images, city surface overlays and illumination. A distant city can be represented by baked views or derived surface imagery and later replaced by streamed geometry. Consider lighting changes, viewing angle, terrain relief and invalidation on construction or demolition; a single screenshot is not a general-purpose intermediate-distance solution.

Logical buildings and active rendered entities must scale independently. Hundreds of thousands of persistent buildings must not imply hundreds of thousands of active detailed meshes or per-frame CPU updates. Persistent GPU-resident instance buffers, changed-record uploads, spatial culling and indirect drawing are long-term candidates; validate support and benefit on target hardware. Do not implement a bespoke urban renderer during M1.

### 7.4 Atmosphere and weather

Atmospheric planets, climate-guided biome distribution, oceans, clouds, winds and weather should look convincing. Expensive climate/geography calculations can run at generation time and feed cheap runtime presentation (e.g. regional weather probabilities and seasonal temperature estimates). Full fluid dynamics is not a goal. Gas giants in M1 can be textured/shaded spheres with procedural band patterns; this is a visual approximation of an atmosphere, not a claim that gas giants lack one.

### 7.5 UI and post-processing composition

UI elements must be assigned according to whether they should participate in world rendering effects. World-anchored indicators that should remain visually stable—such as the system selector and orbit guides—belong in a post-effect overlay pass. Keep them spatially anchored and projected by the system camera, but render them after effects such as black-hole lensing so the effect changes the scene behind them without bending the indicators.

The current system view implements this with two render layers and two cameras:

- Layer 0 is the world scene. The primary 3D camera renders it and owns the black-hole lensing pass.
- Layer 1 is the unwarped system overlay. Orbit gizmos use a dedicated gizmo configuration for this layer; the retained selection indicator and habitability overlay meshes are assigned to it explicitly.
- A second 3D camera follows the primary camera, uses the same projection, and renders layer 1 after the primary view. Its own color buffer is cleared to transparent each frame, then alpha-blended over the already rendered scene without clearing that final output.

Keep the overlay camera's two clear operations distinct: its transparent camera-buffer clear prevents old indicator pixels from accumulating between frames; `CameraOutputMode::Write` must preserve the primary image and alpha-blend the overlay. Leaving the overlay buffer uncleared causes trails during camera movement, while clearing the final output erases the world beneath it.

This arrangement currently covers world-space selection and orbit indicators, not every future UI widget automatically. New overlays must explicitly choose whether they belong in the world-effect pass or after it. Screen-space UI should target an appropriate post-effect UI pass; do not assume that assigning an entity to the system overlay layer also routes Bevy UI widgets there. Add other camera layers or passes only when an effect needs a different composition order.

Current system-view references: [overlay camera and layer configuration](../../src/presentation/scene/gizmo_overlay.rs), [scene camera and selection-layer setup](../../src/presentation/scene/setup.rs), [orbit gizmo group use](../../src/presentation/scene/orbit_visuals.rs), and [black-hole post-processing](../../src/presentation/scene/black_hole_lensing/render.rs).

### 7.6 Interstellar target cues

Interstellar soft aiming can be made more explicit with an optional, temporary crosshair that fades in when a provisional system target is acquired and fades away as the formal lock or cross-view transition takes over. Treat it as a presentation cue only; target acquisition and camera behavior must work without it.

