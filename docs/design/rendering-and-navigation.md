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

Choose an overlay's behavior along three independent axes: whether world effects change it, whether world geometry occludes it, and whether it is world-anchored or screen-anchored. `RenderLayers` route an entity to cameras; layer numbers do not define draw order or share depth between cameras.

Use these composition roles:

- **World scene:** Simulated bodies and their presentation geometry render with world depth and participate in world effects such as black-hole lensing.
- **World-occluded annotations:** World-anchored marks stay visually stable but are hidden by nearer opaque or depth-writing simulated geometry. Render them in the system world camera so they use its depth buffer. If a post-process changes screen positions, compensate their projected positions for that effect so the final image keeps the annotation stable while depth testing occurs against the same source pixels.
- **Foreground overlays:** Selection cues, surface overlays and UI that must remain visible over bodies render after world effects without testing against world depth. Screen-space Bevy UI needs a suitable UI camera/pass; assigning a `RenderLayers` component to a UI node does not route it like a 3D entity.

The system view implements these roles with separate routing layers and cameras:

- Layer 0 contains the system world. The primary 3D camera renders it and runs the black-hole lensing pass.
- Layer 5 contains system annotations that use world depth. Orbital indicators use this layer and the primary camera. Their projected points are pre-compensated with the same screen-space source mapping as the lensing shader, so the final guides stay straight while opaque bodies can occlude them.
- Layer 1 contains foreground system overlays, including the retained selection indicator and habitability overlay. A second 3D camera follows the primary camera, uses the same projection, and composites this layer after world effects.
- Layer 4 is reserved for orbit guides during the system/interstellar handoff. A dedicated camera follows the system camera and renders these guides while the foreground overlay camera is showing the interstellar source view.

Keep the foreground overlay camera's clear operations distinct: its transparent camera-buffer clear prevents old pixels from accumulating between frames; `CameraOutputMode::Write` preserves the primary image and alpha-blends the overlay. Leaving the overlay buffer uncleared causes trails during camera movement, while clearing the final output erases the world beneath it.

The lens compensation follows the current black-hole mapping. The lens pass deliberately leaves pixels unchanged when it detects foreground geometry in front of the black hole, so guides can shift locally where that safeguard bypasses the mapping. It paints the dark core directly, which continues to hide guides crossing the core. Revisit the compensation if the lens mapping changes or another screen-space effect needs stable, depth-aware annotations. Add a camera or pass only when its effect, depth, or composition behavior requires it.

Current system-view references: [overlay cameras and gizmo layers](../../src/presentation/scene/gizmo_overlay.rs), [scene camera and selection-layer setup](../../src/presentation/scene/setup.rs), [orbit gizmo projection](../../src/presentation/scene/orbit_visuals.rs), and [black-hole post-processing](../../src/presentation/scene/black_hole_lensing/render.rs).

### 7.6 Interstellar target cues

Interstellar soft aiming can be made more explicit with an optional, temporary crosshair that fades in when a provisional system target is acquired and fades away as the formal lock or cross-view transition takes over. Treat it as a presentation cue only; target acquisition and camera behavior must work without it.

