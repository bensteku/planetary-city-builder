# Scene command and scenario API

The development HTTP surface is opt-in. Build and run it from the repository root:

Every supported feature-level action, state manipulation and data/state query must be represented in the shared `game.*` interface. Add new commands and read-only queries as features are implemented; the interface should cover the feature's full supported behavior, not only its primary flow. Follow the shared action rules in [AGENTS.md](../AGENTS.md).

```powershell
cargo run --features dev-control -- --control-http
```

The main API listens on `127.0.0.1:15702`. It uses Bevy Remote Protocol's JSON-RPC 2.0 request envelope. The server registers only the `game.*` methods described below; Bevy's generic ECS read and mutation methods are removed before the HTTP transport starts. The HTTP feature is disabled in ordinary runs.

Each request uses this shape:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "game.action",
  "params": {}
}
```

The `params` and result payloads use schema version `3`. Version 3 removes the ring-wake debug-view actions. `game.describe` returns the current method and action names, physical units, generation settings and the ring-generation inspection schema. `game.inspect` is read-only and returns camera/navigation state including the dynamic overview maximum zoom distance and whether the camera is at that limit, the actual ECS camera transform, display scaling, simulation clock and ambient fill, overlay visibility, per-body unresolved reflected-light marker estimates, generation provenance, normalized profile weights and effective generation ranges, orbital frames, physical and display-space body positions, per-body local orbit display scaling, editable values with source flags, analytic spin orientation, ring occurrence outcomes and generated profile/material/gap/Roche/Hill values, per-ring minor-moon wake eligibility and interaction diagnostics, deterministic appearance version/seed/profile/palette and surface strengths, per-star appearance seed, effective temperature derived from luminosity and radius, blackbody color, chromosphere layer representation and corona activity-complex current site center/orientation/footpoint parameters, seed, mean site-cycle duration, current site duration/progress, whether an outburst is scheduled for that site, its timing and amplitude, and current eruption strength/progress; each star also reports magnetic active-region tracks and, per track, local center, angular radius, activity strength, lifecycle progress, duration and seeded sunspot weight/visibility so their analytic migration can be inspected. It also reports minor-body shape, fitted interaction envelope and mesh-cache state, the minor-body close-up context, shared render-frame origin and visible context IDs, gas-giant per-lane signed rates and wrapped bulk/fine phases (plus cap phases), storm seed/current centers and signed drift rate, relative wind in m/s, exterior deflection strength and downstream sign, radius and generated shape, ripple offsets and current edge phase, core/collar phase seeds and current phases, seeded interior-eddy inputs and normalized supports, circulation and white-cloud profiles, the current presentation illumination gain, per-body flux-weighted stellar illumination visibility and camera-facing stellar visibility, and recent regeneration timings/counts.

For each star, `site_capacity` reports the maximum of eight seeded magnetic active-region tracks and `active_site_count` reports how many have at least 0.08 lifecycle strength at the current simulation time. These tracks are not a count of visible sunspots: `surface_spot_groups` reports every active-region track and its `sunspot_weight`, `sunspot_strength` and `visible_sunspot` state. `visible_sunspot_site_count` counts only groups above the same 0.08 visibility threshold. Each region has its own seeded 20–36 day mean period and phase; each replacement gets a seeded 40–60% active window with smooth birth and fade. `site_duration_days` is the underlying schedule duration; `effective_site_duration_sim_days` applies `site_time_multiplier`. Star inspection also reports `jet_strand_count`, `loop_site_indices`, `jet_site_indices`, `filament_strand_count` and `filament_site_indices`, plus each seeded jet event with its scheduled state, index, progress, effective strength, duration, length scale and orientation, and each filament with its mapped site, activity, active flag, progress and duration. Up to eight loops can map to sites 0–7; the three larger jets use sites 0, 3 and 6; four cool filaments use sites 0, 2, 4 and 6 and sit near their region boundaries. Granulation and a quiet chromospheric network remain distributed across the full globe.

Large-scale coronal inspection reports `coronal_hole_capacity` (two), `active_coronal_hole_count`, `streamer_fan_capacity` (three) and `active_streamer_fan_count`. `coronal_holes` reports each independent mask's local center, angular radius, strength, seeded event index, progress and duration. `streamer_fans` reports each independent root, angular root width, orientation, radial length and spread in stellar radii, strength, event index, progress and duration. These counts describe the active visual layer at the current simulation time; the masks reduce chromosphere emission only and do not alter photosphere color.

## Actions

Submit one action with `game.action`:

```json
{
  "schema_version": 3,
  "request_id": "focus-earth-01",
  "action": {"type": "focus_body", "body_id": "system-1/planet-0"}
}
```

Supported action types are:

- `orbit_camera`: `delta_physical_px: [x, y]`
- `pan_camera`: `delta_physical_px: [x, y]`
- `zoom_camera`: `wheel_steps: number`
- `focus_body`: stable `body_id` string such as `system-1/planet-0/moon-0`
- `look_at_body`: `body_id`; rotates the camera to face the body while keeping the camera position and zoom distance fixed. This does not change selection; subsequent orbit, pan, zoom, focus, or return actions resume normal camera navigation.
- `cycle_major_body_look_target`: aims at each star, planet, and major moon from inner to outer system extent, then wraps to the first body. Minor moons are skipped.
- `regenerate_minor_body_appearance`: `body_id` of the currently focused minor moon; advances its deterministic shape seed and regenerates its cached mesh and surface palette without changing physical or orbital state
- `return_to_overview`
- `clear_selection`
- `toggle_ui_overlays`: toggles visibility of selection and orbit indicators; `game.inspect` reports `ui_overlays_visible`
- `cycle_scale_mode`
- `cycle_simulation_speed`: cycles through 1 second, 3 seconds, 1 minute, 1 hour, 6 hours, 12 hours, 1 day, and 1 week of sandbox time per real second; it preserves pause state.
- `set_scale_mode`: `mode` is `adaptive`, `presentation`, or `physical`
- `toggle_pause`: toggles pause without changing the selected time scale.
- `pause_time`
- `resume_time`
- `set_simulation_time`: `elapsed_seconds` is a finite, nonnegative sandbox time in seconds; use this before pausing to reproduce an orbital phase.
- `set_ambient_light`: `color_srgb` has three finite components in `0..=1`; `brightness` is finite in `0..=10000`.
- `set_body_mass`: `body_id`, positive `mass_kg` up to `1e100`. Derived stellar radius/luminosity update unless authored; Kepler rates remain derived unless overridden.
- `set_body_radius`: `body_id`, `radius_m` in `1e-20..=1e29`.
- `set_star_luminosity`: `body_id`, positive `luminosity_w`; the renderer caps extreme light output while inspection preserves the authored physical value.
- `set_body_spin`: `body_id`, `spin` with unit `pole_system` in system coordinates, signed `angular_speed_rad_s`, and `phase_at_epoch_rad`. Angular speed is signed radians per second; phase is radians at simulation time zero.
- `set_body_orbit`: `body_id`, full `orbit` record in SI units and radians, including optional `mean_motion_override_rad_s`.
- `set_frame_orbit`: `frame_id` as `{ "system": 1, "index": 1 }`, with the same orbit record. This sets a nested frame's barycenter path around its parent frame's barycenter; a root frame has no such path. Use `set_frame_pair_orbit` to edit a pair's relative separation and derive both component offsets together.
- `set_frame_pair_orbit`: `frame_id` and an orbit record describing the relative Kepler orbit between that frame's two direct members. Their individual barycentric orbits are derived from their masses; this action edits the pair's separation and phase.
- `regenerate_system`: `seed` and a full `GenerationConfig`; this replaces the current generated model, clears selection and resets the camera to overview. Sandbox time and scale mode are retained. Its command completes after replacement, and following scenario actions wait until the new system is installed.

Press `I` to run the temporary lighting-debug shortcut. It submits `cycle_major_body_look_target`, which uses the same fixed-position aiming behavior as `look_at_body`, ordered by cumulative system orbit extent. The current target is reported as `game.inspect.navigation.camera.aim_body_id`; the camera transform is reported separately from the unchanged navigation zoom distance.

When a non-star body's projected diameter falls below one physical pixel, the renderer may draw a small cross-shaped point cue if its estimated reflected pixel flux is high enough. The estimate uses the generated base color as a reflectance proxy, physical star distances and luminosities, a diffuse-sphere phase function, and current projected area. This point cue is part of body presentation and remains visible when `toggle_ui_overlays` hides selection and orbit indicators. `game.inspect.bodies[].unresolved_body_marker` reports `projected_diameter_px`, `reflected_pixel_flux_estimate`, and marker `opacity`; the flux estimate is a relative visual score, not a physical photometric unit.

Generation settings are a `profile_weights` object (`solar_like`, `compact_rocky`, `giant_rich`, `multiple_star`) plus optional values in `overrides`, `gas_giant_appearance`, and the independent `minor_moons` object. A profile is a probabilistic tendency; weights blend distributions before sampling. Override fields omitted or set to `null` use their documented default or profile blend. The current override field names are `star_count`, `planet_count`, `major_moons`, `star_mass_kg`, `star_radius_multiplier`, `star_luminosity_multiplier`, `planet_orbit_radius_m`, `planet_eccentricity`, `planet_inclination_rad`, `rocky_planet_radius_m`, `rocky_planet_density_kg_m3`, `gas_giant_radius_m`, `gas_giant_density_kg_m3`, `moon_eccentricity`, `binary_separation_m`, `outer_companion_separation_m`, `stellar_orbits`, `planetary_orbits`, `star_spin_period_s`, `rocky_planet_spin_period_s`, `gas_giant_spin_period_s`, `moon_spin_period_s`, `body_spin_tilt_rad`, `gas_giant_probability`, `moon_tidal_lock_probability`, `ring_system_probability`, and `force_innermost_gas_giant_ring`. `overrides.major_moons` is an optional settings object with separate rocky/gas-giant occurrence probabilities, budget-fraction ranges and candidate-mass ranges, plus icy probability and material-conditioned density ranges. `ring_system_probability` defaults to 0.35 and is applied independently to gas giants only. Selected systems without a valid stable interval are omitted and reported as `no_stable_region`, so the realized ring count can be below the occurrence rate. `force_innermost_gas_giant_ring` defaults to `false`; when true, it forces the ring on the gas giant with the smallest semimajor axis and fails generation if none exists or it has no stable ring region. The ordinary `cargo run --release` startup sets this flag to `true`; regeneration defaults to `false` unless requested. Star radius and luminosity multipliers scale their mass-derived stellar-sequence values. Ranges use `{ "min": number, "max": number }`; counts use `{ "min": integer, "max": integer }`. `moon_tidal_lock_probability` is a per-moon chance: profile defaults are 80% Solar-like, 85% compact rocky, 90% giant-rich, and 75% multiple-star. Unlocked moons draw a rotation period from `moon_spin_period_s`; locked moons rotate at their orbital mean motion and are oriented toward their parent at the epoch. This is a generated initial state, not simulated tidal evolution, and the percentage is not a physically calculated timescale. Spin-tilt ranges constrain the generated pole's angle from the ecliptic normal; default sampling uses a 16-degree Rayleigh spread, with a 5% isotropic outlier draw so highly tilted or even retrograde poles remain possible but uncommon. Narrowing `body_spin_tilt_rad` constrains both draws to the requested angular interval.

`overrides.stellar_orbits` edits binary and outer-companion shape and sampling directly: `binary_eccentricity` and `outer_companion_eccentricity` are supported eccentricity ranges; `inclination_rad` is the stellar-orbit inclination range; `short_period_eccentricity_max`, `circularization_period_days`, and `full_eccentricity_period_days` control a smooth period-dependent upper eccentricity cap; `eccentricity_power` sets the sampled law `p(e) ∝ e^power`; `semi_major_axis_log10_std_dev_dex` controls the spread of each bounded log-normal semimajor-axis draw around the geometric midpoint of `binary_separation_m` or `outer_companion_separation_m`; and `hierarchy_safety_factor` scales the hierarchical-triple stability threshold. Each range uses the standard `{ "min": number, "max": number }` shape. Distances are meters, periods are days, and angles are radians. In the Solar-like profile, binary support is 0.1–20,000 AU with a 1.5-dex spread centered at the geometric midpoint; outer-companion support is 10–100,000 AU. The profiles support eccentricities up to 0.65–0.7, suppress eccentricity for periods below roughly 10 days, and reach full configured support by roughly 1,000 days. Relative orbital periods are then derived from semimajor axis and the participating stellar masses with Kepler's law. Triple generation rejects outer orbits that fail the configured hierarchical stability criterion.

`overrides.planetary_orbits` sets `circumstellar_probability` (the chance to choose a planet family around one randomly selected star in a multiple-star system), `circumstellar_semi_major_axis_m` (the supported S-type planet semimajor axes), `stability_margin` (fractional buffer outside empirical stability boundaries), and `orbital_plane_tilt_rad` (tilt from the host star or frame's stellar plane). For binary and triple systems, generated planets use either a circumstellar S-type zone or a circumbarycentric P-type zone. Candidate zones are clipped to the configured semimajor-axis support using the empirical Holman–Wiegert critical-radius fits and the maximum generated planet eccentricity. A hierarchical triple may use a stable zone around the inner pair or the whole-system barycenter. The family is currently selected as one architecture for the generated planet set; it does not mix S-type and P-type planets in one system. Profile weights blend these settings the same way as other generation tendencies, and the resolved values are available through `game.inspect`.

`minor_moons` uses a host-conditioned Poisson count, truncated by `count_per_planet: {"min": 0, "max": 200}`. Its base means are 0.7 for rocky hosts, 100 for unringed gas giants, and 140 for ringed gas giants; these scale mildly with host mass using `host_mass_count_exponent: 0.12`. At Jupiter mass, the default expected counts are about 100 for unringed and 140 for ringed giants; the per-host cap is 200. `radius_m` bounds a differential size distribution dN/dR proportional to R^-2.8 over 3,000-30,000 m. A material category is sampled from host type, distance relative to the approximate stellar ice line, and orbit class; its category density range is intersected with `density_kg_m3: 300-10,000 kg/m^3`, then density and radius determine mass. Regular moons use low eccentricities and near-equatorial prograde orbits within 0.3 of the Hill radius. The `high_eccentricity_probability: 0.15` branch generates irregular satellites with eccentricities 0.10-0.55, broad host-equator inclinations and a 70% retrograde bias; their stable outer bounds are 0.4 Hill for prograde and 0.55 Hill for retrograde orbits. If a ringed host has a stable overlap between its ring annulus and regular-moon orbit bounds, generation creates at least two ring-plane moonlets at distinct interior radii when the per-host count cap allows; eccentricity is limited so each full radial orbit stays within that overlap. `ring_plane_orbit_probability: 0.70` is the chance to add a third near the outer part of the annulus. The two baseline bodies are coplanar with the host equator; the optional third uses a 0.35-degree Rayleigh spread. `spin_period_s` defaults to 7,200-86,400 s and is floored at an approximate rubble-pile breakup period for freely rotating bodies. Synchronous-spin probability defaults to 0.45 for regular and 0.95 for ring-plane bodies; locked bodies use the orbital mean motion and face the host at the epoch, while irregular satellites remain freely rotating. `game.inspect` exposes each body's material and orbit class in `minor_moon_properties`, alongside bulk density, orbit, mass, radius and spin. These generation settings use the shared typed `regenerate_system` action.

`gas_giant_appearance` is optional and defaults to `{}`. It supports `whimsy` from `0` (mostly Solar-System-inspired colors and an 8% default marbled-style chance) to `1` (broadly varied stylized palettes and a 50% default marbled-style chance), plus optional `marbled_style_probability` and `base_color_srgb`, `band_color_srgb`, and `storm_color_srgb` RGB triples with components in `0..=1`. If provided, `marbled_style_probability` sets the exact per-gas-giant chance from `0` to `1`, overriding the whimsy-based default. Otherwise, the generated style is deterministically sampled from each body's appearance seed. The two standalone styles are the existing irradiation-shaped banded clouds and a domain-warped marbled cloud flow; style selection does not alter physical properties or palette generation. Realistic-mode color remains a tendency: most bodies stay near an irradiation-biased palette, while a minority receive a larger color shift. The stylized palette samples a broad hue range rather than selecting among a few fixed presets. Explicit colors override their corresponding generated color after the whimsy blend; the settings are system-wide for gas giants. Generated storm colors derive from the planet's base/band palette: low-chroma bodies get darker, near-neutral storms; warm palettes stay warm; cool palettes stay blue/cyan, with bounded per-storm hue, saturation and brightness variation. Whimsy widens the allowed variation. An explicit `storm_color_srgb` anchors variants to that authored color. Band contrast, turbulent breakup, storm density and shallow cloud-top relief vary continuously with an estimated irradiation factor. That factor uses total stellar luminosity and the gas giant's time-averaged Keplerian orbit (`a`, `e`); in multi-star systems the luminosities are summed as a broad tendency, not evaluated as a detailed illumination or climate model. These are appearance-generation controls and do not change physical generation or consume its random stream.

For example, regenerate a deterministic hierarchical triple with a blended profile and explicit planetary count range:

```json
{
  "schema_version": 3,
  "request_id": "triple-42",
  "action": {
    "type": "regenerate_system",
    "seed": 42,
    "config": {
      "profile_weights": {
        "solar_like": 0.5,
        "compact_rocky": 0.1,
        "giant_rich": 0.1,
        "multiple_star": 0.3
      },
      "overrides": {
        "star_count": { "min": 3, "max": 3 },
        "planet_count": { "min": 4, "max": 6 }
      }
    }
  }
}
```

For example, set a subdued cool fill without changing the solar light:

```json
{
  "schema_version": 3,
  "request_id": "set-night-fill-01",
  "action": {
    "type": "set_ambient_light",
    "color_srgb": [0.20, 0.25, 0.36],
    "brightness": 0.8
  }
}
```

The action is validated, queued, then applied by the same executor used by mouse and keyboard controls. `completed` means the action was applied; camera focus transitions can continue afterward. Receipts start with `status: "queued"`; poll `game.command_status` for completion or rejection:

Focusing a moon frames the moon and its parent together, using the current orbital position and camera viewport. The moon remains the camera anchor while it moves.

```json
{"schema_version": 3, "request_id": "focus-earth-01"}
```

For scenario polling, `request_ids` accepts up to 128 IDs and returns a result for each:

```json
{"schema_version": 3, "request_ids": ["nav-smoke/step-0", "nav-smoke/step-1"]}
```

The queue and status history are bounded. A full queue or recently reused request ID is rejected. IDs can be reused after their result ages out of the retained history.

Minor-body shape descriptors drive deterministic irregular mesh and rocky surface-appearance generation. Four mesh LODs (up to 5,120 triangles per shape) are cached with a 256-descriptor cap; the default 164-body system fits, while bodies beyond the cap use the shared sphere proxy; the initial axis scale, noise frequencies/amplitudes and radial bounds are named generation constants for later visual tuning. In Presentation mode, minor-moon display radius is monotonic in physical radius and uses a dimensionless 50× exaggeration after converting meters to system-scene display units. Their centers and orbit paths use the host display-radius / host physical-radius factor, keeping them registered to their host and ring lanes. Adaptive and Physical mode size and position mapping remain unchanged here; Adaptive ring-host moonlets retain their existing ring-aligned mapping. Focusing a minor body preserves the active scale mode. In Adaptive mode it uses an earlier camera-distance curve to adapt the wider system: it is fully physical by 0.0001 display units and fully Adaptive by 32 display units. Changing scale while focused applies the selected mode and smoothly retargets the camera. Minor focus does not add context-spacing expansion between planets. `game.inspect.minor_body_closeup` reports the selected body, host, shared render-frame physical origin, core context IDs, current scale blend and cache limits; `game.inspect` reports each body's and orbital frame's presentation orbit-clearance multiplier. The shared camera-relative renderer subtracts `DVec3` positions before `f32` conversion; all bodies, orbit paths and rings remain available. Zooming out follows the same Adaptive distance curve. `game.action` with `return_to_overview` returns to the saved overview camera pose.

## Scenario files

`game.run_scenario` accepts a JSON file containing an ordered action list. Each step can wait a bounded number of rendered update frames before enqueueing its action. Commands then flow through the same action queue and executor as live requests and normal controls.

Press `J` while a minor moon is fully focused to regenerate its seeded mesh shape and material-aware surface appearance. The same operation is available remotely through `game.action` with these params; the body must be the current focused minor moon:

```json
{"schema_version":3,"request_id":"regenerate-minor-moon-0","action":{"type":"regenerate_minor_body_appearance","body_id":"system-1/planet-0/minor-moon-0"}}
```

Its shape descriptor and regenerated appearance seed are visible in `game.inspect`.

`game.inspect` reports each minor moon's calculated interaction-envelope equatorial and spin-axis semiaxes in units of that moon's physical radius.

Each ring reports its minor-moon wake candidates under `ring_presentation.minor_moon_wakes`. Diagnostics include eligibility, scale, ring-local position and relative flow, fitted interaction envelope, wake support, analytic node geometry, exact ring-plane contact section, plane-distance and overall wake weights, and shader-slot selection. `game.describe` documents current ring-generation and wake behavior. The accepted rendering contract is summarized in [Ring systems](implementation/ring-systems.md).

Eligible wakes move deterministic ring-site centers through the existing 2D expansion, ring-relative shear and contact-diversion map. Material coordinates keep authored ring bands and gaps fixed, and the rendered moon supplies silhouette occlusion. Inclined candidates must have a node inside the dense ring band; their exact fitted-ellipsoid contact section defines the opening, while a smooth plane-distance weight fades the response through approach and departure. The map is stateless and bounded by finite support and eight per-ring shader slots. It creates no 3D grains, mesh deformation or per-particle simulation.

Run the included example and save a screenshot:

```powershell
.
scripts\run-scene-scenario.ps1 -ScenarioPath scenarios\navigation-smoke.json
```

The runner assigns a unique scenario ID and waits for every action result. Before requesting a PNG, it also waits up to five seconds for any camera focus/return transition to finish, reports the actual camera position and rotation alongside its target and the selected body's display-space position, and checks whether that body is in front of the camera. This distinguishes a camera pose that points away from the scene from a rendering issue, and avoids inspecting a focus transition as though it were the final pose. The example pauses the simulation and resets elapsed time to zero, so its orbital phase is reproducible across runs. `wait_frames_before` is useful for letting camera focus transitions finish before the next action. It counts app updates, so its elapsed wall time depends on frame rate.

## Screenshot capture

An agent may request a screenshot only when the user explicitly authorizes it in the current turn. That permission expires at the end of the turn and must be renewed later. Use only `game.capture`; desktop and browser screenshot methods are not permitted. Game launch and data-query RPCs remain available without capture authorization.

Request a primary-window capture with `game.capture`:

```json
{"schema_version": 3, "file_name": "system-overview.png"}
```

The file name is restricted to a flat `.png` name and saved under `captures/`. The response means capture was scheduled; the PNG appears after Bevy completes the next render capture.

## Live examples

PowerShell can send a single command without an external HTTP client:

```powershell
$request = @{
    jsonrpc = '2.0'
    id = 1
    method = 'game.action'
    params = @{
        schema_version = 3
        request_id = 'freeze-scene-01'
        action = @{ type = 'pause_time' }
    }
} | ConvertTo-Json -Depth 8 -Compress

Invoke-RestMethod -Uri 'http://127.0.0.1:15702/' -Method Post `
    -ContentType 'application/json' -Body $request
```

## Limits

The schema exposes the M1.4 physical-model edits and seeded regeneration as typed actions while continuing to reject arbitrary component access. Edits, regeneration, mouse/keyboard input and scenarios pass through the same validation and action queue. The renderer and window are still required for screenshots; the generator, model evaluator and configuration validation remain usable headlessly.
