# Global universe inspection

`game.universe` reads world-construction provenance and a page of catalog records without exposing ECS entity IDs.

```json
{
  "schema_version": 6,
  "catalog_start": 0,
  "catalog_count": 32
}
```

`catalog_start` is an optional zero-based offset into the catalog sorted by stable `SystemId`; it defaults to `0`. `catalog_count` defaults to `32` and must be between `1` and `128`. A start equal to the catalog size returns an empty page; a larger start is rejected.

The result includes the world seed and generator version, the normalized world settings, the Earth-relative playable-region displacement in meters, and starfield seed/version/source-count metadata. Catalog entries include each stable system ID, per-system seed and generator version, global `position_m`, system-to-starfield orientation, and system-local body and orbital-frame IDs and counts.

Use `game.inspect` for the currently active system's detailed local body properties and analytically evaluated positions. Its body IDs use stable domain IDs. `game.universe` contains catalog summaries for unloaded systems and does not create render scenes to answer the query.

`game.universe` is available only through the opt-in development control interface. Its results are read-only.
