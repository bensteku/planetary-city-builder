# Potential habitability

`toggle_habitability_overlay` flips the overlay's enabled state. It takes no fields. The H key, offline scenario steps, and `game.action` all submit this same action to the normal executor. When enabled and the screen data is current, the overlay remains visible across navigation modes and independently of the ordinary UI-overlay toggle.

Each cell is classified from independent orbital-stability and mean-flux checks. Cells passing both are green, with saturation and opacity strongest near the flux-band midpoint. Stable cells outside the flux interval are yellow; their opacity fades with logarithmic distance from the nearest configured flux bound. Cells inside the flux interval but outside the stable annulus are red; their opacity fades with physical distance from the nearest stable radius. Cells failing both checks are transparent. Only green cells count as potentially habitable. The map is not a climate simulation or a guarantee of surface water or life. The default resolution is 128 cells per side, with a maximum of 256.

## Read a family grid

`game.habitability` takes the action API `schema_version`, a stable `family_id`, an optional `cell_start` row-major offset (default `0`), and a required `cell_count` from `1` through `1,024`.

Circumstellar IDs use this shape:

```json
{"kind":"circumstellar","host":"system-1/star"}
```

Circumbarycentric IDs use this shape:

```json
{"kind":"circumbarycentric","frame":{"system":1,"index":0}}
```

For example, the first 256 cells of the primary star's family can be queried with:

```json
{
  "schema_version": 8,
  "family_id": {"kind":"circumstellar","host":"system-1/star"},
  "cell_start": 0,
  "cell_count": 256
}
```

The response includes the algorithm version, generation freshness, family plane and physical extent, cells per side, stable semimajor-axis interval, mean-flux units and interval, flux sampling definition, heatmap palette description, stellar phase sample count, circumstellar sweep margin and sweep phase samples per independent orbit, and the requested slice. Each cell reports its row-major index, grid coordinates, center offset and circular reference-orbit radius in meters, mean flux in Earth-equivalent units (or `null` when the circular orbit intersects a star or a barycentric cell is suppressed by a circumstellar sweep), separate stability and flux classifications, the `suppressed_by_circumstellar_sweep` flag, and the combined `potentially_habitable` result. Mean flux is averaged over the full circular orbit at that radius for each sampled stellar configuration, so it does not depend on the cell’s azimuth. Barycentric cells within any viable circumstellar family's swept maximum-apoapsis support are transparent and are not given a barycentric flux classification. Use `cell_slice.next_start` to continue; it is `null` after the final cell.

The query can return cached screen data while a recomputation is in progress or after one fails. Check `generation_freshness` before interpreting those values. `game.inspect.habitability` provides the enabled state, settings, per-family in-range green-cell and swept-suppression counts, and planet orbit assessments without returning the full grids.
