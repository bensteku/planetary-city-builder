# System generation action

`regenerate_system` takes a `seed` and a full `GenerationConfig` as `config`. The request shape is in the [command API index](../../command-control.md). For exact current fields and units, query `game.describe`.

Pressing `R` draws a seed from the operating-system random source and submits the same `regenerate_system` action with `GenerationConfig::default()`. This deliberately uses the ordinary profile mix instead of the launch system's showcase overrides. The chosen seed is logged and becomes the generated system's inspectable seed, so the result can be reproduced through `game.action`.

## Generation progress events

The headless generation function can emit typed `GenerationProgress` events at each stage boundary. Each event carries a stable stage ID, a display label, a started/completed/failed status, a one-based stage index, and completed/total stage counts. The callback is synchronous and must return promptly; the current scene adapter logs these events with per-stage elapsed time. The generator does not depend on Bevy or a UI, so a later loading screen can relay the same events through a channel and render their labels and coarse stage progress.

| Stage ID | Display label |
|---|---|
| `resolve_configuration` | Resolve generation settings |
| `generate_stars` | Generate stars and orbital frames |
| `evaluate_orbital_families` | Evaluate stable orbital families |
| `generate_planets` | Generate planets |
| `assess_planet_habitability` | Assess generated planet orbits |
| `generate_rings` | Generate ring systems |
| `plan_major_moons` | Plan major-moon populations |
| `assemble_major_moons` | Build planets and major moons |
| `generate_minor_moons` | Generate minor-moon populations |
| `validate_system` | Validate generated system |
| `finalize_system` | Finalize generated system |

## Configuration blocks

- `profile_weights` blends the `solar_like`, `compact_rocky`, `giant_rich` and `multiple_star` generation tendencies before sampling. The weights must be finite, nonnegative and not all zero.
- `overrides` fields are grouped below. Omitted or `null` values use the profile blend or default. Numeric ranges use `{ "min": number, "max": number }`; count ranges use integer endpoints.
  - Counts and major moons: `star_count`, `planet_count`, `major_moons`.
  - Star and planet properties: `star_mass_kg`, `star_radius_multiplier`, `star_luminosity_multiplier`, `planet_orbit_radius_m`, `planet_eccentricity`, `planet_inclination_rad`, `rocky_planet_radius_m`, `rocky_planet_density_kg_m3`, `gas_giant_radius_m`, `gas_giant_density_kg_m3`, `gas_giant_probability`.
  - Moons and binary spacing: `moon_eccentricity`, `binary_separation_m`, `outer_companion_separation_m`, `moon_tidal_lock_probability`.
  - Orbit architecture: `stellar_orbits`, `planetary_orbits`.
  - Spin and rings: `star_spin_period_s`, `rocky_planet_spin_period_s`, `gas_giant_spin_period_s`, `moon_spin_period_s`, `body_spin_tilt_rad`, `ring_system_probability`, `force_innermost_gas_giant_ring`.
- `gas_giant_appearance` controls visual palettes and cloud style, not physical generation. Its fields are `whimsy`, `marbled_style_probability`, `base_color_srgb`, `band_color_srgb` and `storm_color_srgb`. `whimsy` moves from Solar-System-inspired tendencies toward broader stylization; optional style probability and sRGB color overrides can set appearance more directly.
- `minor_moons` controls host-conditioned population counts, size and density support, regular and irregular orbit tendencies, ring-plane moonlets, spin periods and tidal-lock chances. Fields are `count_per_planet`, `rocky_host_count_rate`, `gas_giant_count_rate`, `ringed_gas_giant_count_rate`, `host_mass_count_exponent`, `radius_m`, `size_distribution_exponent`, `density_kg_m3`, `cold_eccentricity`, `high_eccentricity_probability`, `high_eccentricity`, `orbital_plane_tilt_std_dev_rad`, `ring_plane_tilt_std_dev_rad`, `ring_plane_orbit_probability`, `regular_tidal_lock_probability`, `ring_plane_tidal_lock_probability` and `spin_period_s`.

`overrides.major_moons` fields are `rocky_host_occurrence_probability`, `gas_giant_host_occurrence_probability`, `rocky_mass_budget_fraction`, `gas_giant_mass_budget_fraction`, `rocky_moon_mass_kg`, `gas_giant_moon_mass_kg`, `icy_moon_probability`, `icy_density_kg_m3` and `rocky_density_kg_m3`. These control host occurrence, per-host mass budgets, candidate moon masses, icy chance and material-conditioned density.

`overrides.stellar_orbits` fields are `binary_eccentricity`, `outer_companion_eccentricity`, `inclination_rad`, `short_period_eccentricity_max`, `circularization_period_days`, `full_eccentricity_period_days`, `eccentricity_power`, `semi_major_axis_log10_std_dev_dex` and `hierarchy_safety_factor`. They control binary and outer-companion sampling, period-dependent eccentricity limits, semimajor-axis spread and hierarchy safety.

`overrides.planetary_orbits` fields are `circumstellar_probability`, `circumstellar_semi_major_axis_m`, `stability_margin` and `orbital_plane_tilt_rad`. They control circumstellar versus circumbarycentric architecture, circumstellar support, stability margins and orbital-plane tilt. A generated system uses one selected planet-family architecture; candidate regions are clipped to stable support.

`ring_system_probability` is an independent per-gas-giant occurrence chance. A selected host without a stable ring region is omitted, so the realized count can be lower. `force_innermost_gas_giant_ring` forces a ring on the innermost gas giant and fails generation if no eligible stable region exists. Ordinary startup enables this scenario convenience; regenerated systems leave it false unless the config requests it.

## Replacement effects

The action replaces the generated system, clears selection and returns the camera to overview. Sandbox time and selected time scale are retained. The request remains queued until replacement is installed; later scenario steps wait behind it. Invalid config and generation failure reject the action without installing a partial system.
