# Implementation guides

This folder contains feature-specific implementation guides and accepted subsystem summaries. Project-wide design intent remains under [`docs/design/`](../design/). Use the relevant guide for its feature-level code, data contracts and verification; a guide may describe current behavior or authorized planned work.

| Guide | Scope |
|---|---|
| [Gas-giant appearance](gas-storm-implementation.md) | Current gas-giant palette, cloud-band and storm rendering implementation. |
| [Moon systems and ring interactions](moons-and-rings-implementation.md) | Current implementation of major and minor moon generation, presentation, controls and ring relationships. |
| [Ring systems and minor-moon wakes](ring-systems.md) | Accepted ring profile, rendering and 2D moon-wake behavior. |
| [Star-like object visuals](star-like-object-visuals.md) | Planned visual and presentation work for brown dwarfs, white dwarfs, neutron stars and black holes. |
| [Scale-robust rendering and distant-object presentation](scale-robust-rendering-and-distant-object-presentation.md) | Planned system-local camera-relative coordinates and screen-space treatment of unresolved stars, planets and moons. |
| [Interstellar starfield and galaxy view](starfield.md) | Implemented deterministic Gaia-fitted starfield, selected nearby-galaxy, nebula and cluster fixtures, foreground dust attenuation, Milky Way diffuse rendering, and provisional settled-region placement; multi-system and galaxy views remain deferred. |
| [Potential habitability screen](habitability-screen.md) | Implemented generation-time stable-orbit and mean-flux raster, planet orbit assessments, zoom-smooth H overlay, shared inspection, and bounded grid queries. |
