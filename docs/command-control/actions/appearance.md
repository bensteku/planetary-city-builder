# Appearance actions

This page covers `set_ambient_light`, `regenerate_minor_body_appearance` and `cycle_cloud_wind_speed_multiplier`. Their JSON fields are listed in the [command API index](../../command-control.md).

- `set_ambient_light` replaces the scene's ambient fill. `color_srgb` must have three finite components in `0..=1`; `brightness` must be finite and in `0..=10000`. This changes presentation lighting, not stellar luminosity. Record the current values from `game.inspect` if you need to restore them afterward.
- `regenerate_minor_body_appearance` requires the `body_id` of the currently focused minor moon. It advances that body's deterministic shape seed and rebuilds its cached mesh and surface palette; its physical and orbital records stay the same. Other bodies are unaffected.
- `cycle_cloud_wind_speed_multiplier` has no fields. It cycles the gas-giant cloud-advection multiplier through `1`, `1.25`, `1.5`, `2`, `2.5`, `3`, `4`, `6`, `8`, `10`, `20`, `50`, `100`, `250`, `500` and `1000`. The phase offset is adjusted at the change time so the cloud pattern does not jump.

The `J` shortcut for minor-moon appearance regeneration is documented in the [development key toggles reference](../../dev-key-toggles.md).
