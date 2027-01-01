# System generation action

`regenerate_system` takes a `seed` and a full `GenerationConfig` as `config`. The request shape is in the [command API index](../../command-control.md). For exact current fields and units, query `game.describe`.

`config.name_draw_policy` controls generated system and body names. It defaults to `unique`, which draws a displayed name at most once within each system. `allow_redraws` samples each target independently and permits a name to recur. Generation first chooses among each target's eligible lists using effective list weights, then chooses an eligible entry in that list using effective entry weights. Unique mode removes already-used displayed names before each weighted draw; when no eligible names remain, the target keeps its stable ID name. Each target uses a separate name seed stream, so naming does not perturb physical generation. Reproducibility requires the same seed, normalized config and name-list data.

Pressing `R` draws a seed from the operating-system random source and submits the same `regenerate_system` action with `GenerationConfig::default()`. This deliberately uses the ordinary profile mix instead of the launch system's showcase overrides. The chosen seed is logged and becomes the generated system's inspectable seed, so the result can be reproduced through `game.action`.

System regeneration replaces the generated system data in its global catalog record and preserves that record's global localization.

Pressing `G` draws a world seed and submits `rebuild_global_universe` with the currently installed settings. Startup global settings use the ordinary default system-generation config; the active system retains its M1 showcase config, and the first non-active startup slot uses an accreting-black-hole showcase fixture. A rebuild uses the ordinary configured settings and does not preserve either startup fixture. API and scenario requests provide both `world_seed` and a complete normalized `settings` object, which can be copied from `game.universe`; this allows deterministic reconstruction with a different population count. If the current active `SystemId` exists in the rebuilt catalog, it remains active; otherwise the first record in stable ID order is installed. The scene and starfield view are replaced together, while sandbox time and presentation settings remain in their current resources. A generation failure names its catalog slot and leaves the current universe and scene installed.

For global rebuilds, `settings.system_generation.name_draw_policy` applies independently within each generated system.

Global-universe reconstruction runs synchronously, like the existing system regeneration action. The window can stop responding during generation; representative release workload timing remains to be measured.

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
| `assign_names` | Assign system and body names |
| `finalize_system` | Finalize generated system |

## Configuration blocks

- `star_like_object_fixture` is an optional deterministic development fixture. Values are `brown_dwarf`, `white_dwarf`, `neutron_star`, `accreting_neutron_star`, `isolated_black_hole` and `accreting_black_hole`. A fixture creates exactly one central object, uses the request seed for its physical, spin and optional accretion-disk draws, and leaves planet generation controlled by the other config fields. Omit it for normal generation. Its current physical ranges are provisional development inputs and do not define production population weights. Black-hole fixtures use the nonrotating Schwarzschild event-horizon radius; nonzero black-hole spin edits are rejected until a richer physical model is defined.
- `star_like_object_weights` selects a kind for single-center systems. Fields are `star`, `brown_dwarf`, `white_dwarf`, `neutron_star` and `black_hole`; defaults are `90`, `4`, `3`, `2` and `1`, then normalized during resolution. These are game discovery weights, not a population census. Brown dwarfs, neutron stars and black holes are restricted to single-center systems. Multiple-star systems contain ordinary stars; white dwarfs are also single-center-only until mixed-kind multiples are supported. Stellar mass, radius, luminosity and spin overrides require ordinary-star-only weights when a single-center system is allowed, so an explicit stellar override cannot silently be ignored by a different kind draw.
- `accretion_disks` controls physical disk priors and orientation. Fields are `neutron_star_probability` (default `0.5`), `neutron_star_eddington_fraction`, `black_hole_eddington_fraction`, `neutron_star_outer_radius_m`, `black_hole_outer_radius_gravitational_radii`, `black_hole_ambient_capture_probability` (default `0.5`), `planet_clearance_multiplier` (default `1.5`), `system_plane_alignment_probability` (default `0.75`) and `system_plane_alignment_max_tilt_rad` (default 15 degrees). Black holes always get a disk in normal generation; neutron-star presence is independently sampled. Default Eddington-fraction ranges are `1e-4` to `1e-1`, sampled log-uniformly. Neutron-star outer radii default to `1e7` to `4e9` m, log-uniformly. Black-hole outer radii default to `1e3` to `1e5 GM/c^2`, log-uniformly. Neutron-star disks begin at the physical surface; black-hole disks begin at the nonrotating ISCO (`6 GM/c^2`). Neutron-star disks are tagged `fallback_debris`; black-hole source tags are sampled between `fallback_debris` and `ambient_capture`. Disk normals are sampled within the configured tilt cone around the system reference-plane normal at the alignment probability; remaining draws are isotropic. The neutron-star spin and pulsar axis remain independent. Planet periapsides clear the physical disk by the configured multiplier plus the largest supported planet radius. These priors are provisional game-generation inputs, not measured population rates.
- `profile_weights` blends the `solar_like`, `compact_rocky`, `giant_rich` and `multiple_star` generation tendencies before sampling. The weights must be finite, nonnegative and not all zero.
- `stellar_population.weights` selects a stellar MK population independently from `profile_weights`. Its 35 fields are `a_v`, `f_v`, `g_v`, `k_v`, `m_v`, `a_iv`, `f_iv`, `g_iv`, `k_iv`, `m_iv`, `k_iii`, `m_iii`, `o_v`, `b_v`, `o_iv`, `b_iv`, `a_iii`, `f_iii`, `g_iii`, `o_i`, `b_i`, `a_i`, `f_i`, `g_i`, `k_i`, `m_i`, `o_ii`, `b_ii`, `a_ii`, `f_ii`, `g_ii`, `k_ii`, `m_ii`, `o_iii` and `b_iii`. Values must be finite, nonnegative and not all zero; the resolved config stores normalized weights. Existing default weights are unchanged and all newly added fields default to zero. Main-sequence subtype probabilities use a broken-power-law mass prior; other subtype choices are uniform within their supported ranges.
- `overrides` fields are grouped below. Omitted or `null` values use the profile blend or default, except stellar physical fields, which leave the selected class support unconstrained. Numeric ranges use `{ "min": number, "max": number }`; count ranges use integer endpoints.
  - Stellar physical support: `star_mass_kg` is a hard mass range in kg. `star_radius_multiplier` and `star_luminosity_multiplier` constrain class-relative physical scale factors; they must intersect the selected class support, and luminosity remains derived from effective temperature and radius. A config that cannot support every positively weighted population is rejected.
  - Counts and major moons: `star_count`, `planet_count`, `major_moons`.
  - Star and planet properties: `star_mass_kg`, `star_radius_multiplier`, `star_luminosity_multiplier`, `planet_orbit_radius_m`, `planet_eccentricity`, `planet_inclination_rad`, `rocky_planet_radius_m`, `rocky_planet_density_kg_m3`, `gas_giant_radius_m`, `gas_giant_density_kg_m3`, `gas_giant_probability`.
  - Moons and binary spacing: `moon_eccentricity`, `binary_separation_m`, `outer_companion_separation_m`, `moon_tidal_lock_probability`.
  - Orbit architecture: `stellar_orbits`, `planetary_orbits`.
  - Spin and rings: `star_spin_period_s`, `rocky_planet_spin_period_s`, `gas_giant_spin_period_s`, `moon_spin_period_s`, `body_spin_tilt_rad`, `ring_system_probability`, `force_innermost_gas_giant_ring`.
- `gas_giant_appearance` controls visual palettes and cloud style, not physical generation. Its fields are `whimsy`, `marbled_style_probability`, `base_color_srgb`, `band_color_srgb` and `storm_color_srgb`. `whimsy` moves from Solar-System-inspired tendencies toward broader stylization; optional style probability and sRGB color overrides can set appearance more directly.
- `minor_moons` controls host-conditioned population counts, size and density support, regular and irregular orbit tendencies, ring-plane moonlets, spin periods and tidal-lock chances. Fields are `count_per_planet`, `rocky_host_count_rate`, `gas_giant_count_rate`, `ringed_gas_giant_count_rate`, `host_mass_count_exponent`, `radius_m`, `size_distribution_exponent`, `density_kg_m3`, `cold_eccentricity`, `high_eccentricity_probability`, `high_eccentricity`, `orbital_plane_tilt_std_dev_rad`, `ring_plane_tilt_std_dev_rad`, `ring_plane_orbit_probability`, `regular_tidal_lock_probability`, `ring_plane_tidal_lock_probability` and `spin_period_s`.
- `name_draw_policy` is `unique` (the default) or `allow_redraws`. Unique draws apply within one system; a shortage leaves remaining system/body ID names intact.

Stellar generation supports all 35 ordinary MK spectral/luminosity groups: O-M in classes V, IV, III, II and I. The current K III subtype range is K1-K9 and M III is M0-M4; other groups use decimal subtypes 0-9. Class selection and within-class physical draws use separate stable per-star RNG streams. The generated system stores normalized stellar and star-like object weights in its config and resolved config; `generator_version` identifies the generation algorithm. The startup showcase uses a solar-type preset that constrains its single primary to one solar mass and ordinary-star kind.

`overrides.major_moons` fields are `rocky_host_occurrence_probability`, `gas_giant_host_occurrence_probability`, `rocky_mass_budget_fraction`, `gas_giant_mass_budget_fraction`, `rocky_moon_mass_kg`, `gas_giant_moon_mass_kg`, `icy_moon_probability`, `icy_density_kg_m3` and `rocky_density_kg_m3`. These control host occurrence, per-host mass budgets, candidate moon masses, icy chance and material-conditioned density.

`overrides.stellar_orbits` fields are `binary_eccentricity`, `outer_companion_eccentricity`, `inclination_rad`, `short_period_eccentricity_max`, `circularization_period_days`, `full_eccentricity_period_days`, `eccentricity_power`, `semi_major_axis_log10_std_dev_dex` and `hierarchy_safety_factor`. They control binary and outer-companion sampling, period-dependent eccentricity limits, semimajor-axis spread and hierarchy safety.

`overrides.planetary_orbits` fields are `circumstellar_probability`, `circumstellar_semi_major_axis_m`, `stability_margin` and `orbital_plane_tilt_rad`. They control circumstellar versus circumbarycentric architecture, circumstellar support, stability margins and orbital-plane tilt. A generated system uses one selected planet-family architecture; candidate regions are clipped to stable support.

`ring_system_probability` is an independent per-gas-giant occurrence chance. A selected host without a stable ring region is omitted, so the realized count can be lower. `force_innermost_gas_giant_ring` forces a ring on the innermost gas giant and fails generation if no eligible stable region exists. Ordinary startup enables this scenario convenience; regenerated systems leave it false unless the config requests it.

## Replacement effects

The action replaces the generated system, clears selection and returns the camera to overview. Sandbox time and selected time scale are retained. The request remains queued until replacement is installed; later scenario steps wait behind it. Invalid config and generation failure reject the action without installing a partial system.
