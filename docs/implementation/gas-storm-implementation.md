# Gas-giant appearance implementation

**Status — Current appearance accepted.** The owner accepted the gas-giant banded and marbled appearance, including moving storms and surrounding cloud-flow detail. Release-mode GPU cost has not been measured.

## Appearance data

Gas-giant appearance version 30 derives palette, bands, storm traits, flow rates and phase seeds from the system seed and stable body ID. Appearance uses independent random streams and does not change physical generation. Each body has up to ten band records and eight storm records. The shader supports both banded and marbled styles; `whimsy` blends generated palettes toward stylized colors, and authored sRGB settings can override cloud, band and storm colors.

Palette and cloud traits respond continuously to an estimated mean stellar irradiation. Multi-star illumination is combined as a visual tendency; it is not a climate calculation.

## Rendering behavior

Zonal bands follow the body's spin axis and fade toward more homogeneous polar caps. Longitude and latitude noise adds east-west filaments, interface turbulence and subtle cloud variation. Band widths, palettes, flow traits and cloud-top relief vary by generated profile.

Seeded storm profiles share one spherical footprint model across banded and marbled styles. Storms have generated size, aspect, edge shape, prominence and color. Signed analytic phases drive center drift, separate interior circulation and edge changes. Relative wind bends surrounding bands or marble and can create sparse downstream wake detail. These are deterministic shader fields evaluated from sandbox time, not a fluid simulation.

The shader applies the common illumination path after surface compositing. Shallow cloud-top displacement and matching normals are render-only visual cues. Solid rocky and icy surfaces use separate procedural surface paths; minor-moon material palettes and crater details are summarized in [Moon systems and ring interactions](moons-and-rings-implementation.md).

## Controls, inspection and bounds

The shared generation settings expose `gas_giant_appearance` palette controls. `game.inspect` reports appearance version and seed, style, palettes, band traits, signed lane rates and phases, storm traits and phases, and illumination gain. Ordinary settings and shared generation actions use the same validated behavior as development commands.

The fragment path evaluates four longitude/latitude cloud-noise fields and checks at most eight storm profiles. Up to ten band palette and trait records are generated once per body. Cloud-top relief evaluates two bounded noise fields per vertex. Palette and feature data are created during scene population; frame updates supply position, wrapped phase and illumination values.

There is no simulated cloud volume, atmospheric circulation, weather or climate. Cloud-top relief is not solid terrain. Release GPU timing has not been collected; the owner reports that the system view remains smooth on the tested setup.

## Implementation references

- [Shared solar-mapped material](../../assets/shaders/solar_mapped_material.wesl)
- [Gas-giant palette and storm traits](../../src/presentation/scene/appearance/gas_giant.rs)
- [Gas appearance generation](../../src/presentation/scene/appearance/surface_palette.rs) and [surface records](../../src/presentation/scene/appearance/surface.rs)
- [Cloud wind and phase generation](../../src/presentation/scene/appearance/cloud_wind.rs)
- [Appearance inspection](../../src/presentation/remote/inspection.rs)
