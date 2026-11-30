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

