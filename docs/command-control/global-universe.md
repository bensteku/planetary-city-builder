# Global universe inspection

`game.universe` reads world-construction provenance and a page of catalog records without exposing ECS entity IDs.

```json
{
  "schema_version": 1,
  "catalog_start": 0,
  "catalog_count": 32
}
```

`catalog_start` is an optional zero-based offset into the catalog sorted by stable `SystemId`; it defaults to `0`. `catalog_count` defaults to `32` and must be between `1` and `128`. A start equal to the catalog size returns an empty page; a larger start is rejected.

The result includes the world seed and generator version, normalized world settings, and system-position distribution metadata: `version`, `semi_axis_factors_xyz` in the region frame, `base_long_axis_starfield_xyz`, `region_to_starfield_rotation_xyzw`, and `maximum_galactic_plane_tilt_rad`. The starfield frame uses +X toward the Galactic center, +Y toward galactic longitude 90 degrees, and +Z toward the north Galactic pole. The region's long axis targets +Y, so it reads horizontally in the default core-facing view; its seeded plane tilt remains within the reported limit from Galactic XY. The result also reports the Earth-relative playable-region displacement in meters and starfield seed/version/source-count metadata. `settings.system_count` is the exact requested catalog count; `settings.maximum_system_count` is the per-world budget and must be at least that count and no greater than the hard maximum. Catalog entries include each stable system ID and stored name, per-system seed and generator version, global `position_m`, system-to-starfield orientation, and system-local body and orbital-frame IDs and counts. `system_local.body_names` is aligned with `system_local.body_ids`; active-system metadata is returned as `active_system_name`.

`limits` reports the development startup default of 32 systems, the hard maximum of 1,024 systems, a 4 GiB estimated retained-record budget, and a 17,000,000,000-unit deterministic work budget. `resource_estimate` reports both estimates for the installed settings. Validation applies them before catalog allocation or any per-system generation. The retained-byte estimate uses configured maximum stars, planets, moons, family grids and grid cells, habitability assessments, ring gaps, and capacity for the current provisional system/body name strings. It includes a fixed estimate for catalog-map node overhead, but excludes allocator metadata, temporary generation buffers, starfield storage, and the active render scene.

Startup currently installs a 32-record catalog: the active M1 showcase record, a deterministic accreting-black-hole showcase in the first non-active slot, and 30 ordinary seeded records. The black-hole slot keeps its generated stable ID and playable-world localization. A `G` shortcut rebuild uses the ordinary configured generation settings and does not preserve startup showcase fixtures. Edit `DEFAULT_GLOBAL_SYSTEM_COUNT` to change this development default. `settings.system_count` remains part of the complete typed rebuild action and can be set independently by scenarios and development commands; a future user-facing setting can use the same field.

The work unit is one configured maximum family-grid cell visit for each stellar phase sample and stellar source, plus one possible body record. This models the dominant family-screen traversal as a deterministic proxy; it is not a wall-time promise and does not count every bounded sweep-mask or generation operation. Existing per-system and star-count limits bound those additional operations. A 1,024-system catalog with default system-generation settings fits both budgets; higher-resolution inputs can reduce the supported catalog count.

Use `game.inspect` for the currently active system's detailed local body properties and analytically evaluated positions. Its body records include the stored `name` and stable domain `id`. The bounded `name_indicators` array reports visible and fading labels with their stable subject IDs, screen-space positions in logical pixels, opacity, and selected state. `game.universe` contains catalog summaries for unloaded systems and does not create render scenes to answer the query. Current generated names are provisional stable-ID strings held in the data model.

`game.universe` is available only through the opt-in development control interface. Its results are read-only.
