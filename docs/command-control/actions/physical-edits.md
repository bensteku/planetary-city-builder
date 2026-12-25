# Physical body and frame edits

This page covers `set_body_mass`, `set_body_radius`, `set_star_luminosity`, `set_body_spin`, `set_body_orbit`, `set_frame_orbit` and `set_frame_pair_orbit`. Their JSON fields are listed in the [command API index](../../command-control.md). Physical distances use meters, masses use kilograms and angles use radians.

## Body values

- `set_body_mass` requires a positive `mass_kg` no greater than `1e100`. It marks the mass as authored. For stars, mass-derived radius and luminosity also change when those values have not been authored. Orbital-frame masses and non-overridden pair offsets are recalculated from the new component masses.
- `set_body_radius` takes `radius_m` from `1e-20` through `1e29` and marks the radius as authored.
- `set_star_luminosity` takes a positive finite `luminosity_w` and only applies to stars. Values outside the renderer's finite range are rejected; inspection retains the authored physical value when rendering caps extreme output.
- `set_body_spin` takes a `spin` record with a unit `pole_system` vector, signed `angular_speed_rad_s`, and `phase_at_epoch_rad` at simulation time zero.
- `set_body_orbit` takes a complete `orbit` record in SI units and radians. `mean_motion_override_rad_s` is optional; without it, mean motion remains derived.

These actions mark the edited property as an override. Invalid values, missing body IDs, a non-star luminosity target, or a body without an orbit are rejected before the update is written.

## Orbital frames

`frame_id` is an object such as `{"system":1,"index":1}`.

- `set_frame_orbit` edits a nested frame's barycenter orbit around its parent frame's barycenter. A root frame has no parent orbit and cannot use this action.
- `set_frame_pair_orbit` edits the relative Kepler orbit of a frame's two direct members. The action derives their barycentric offsets from their masses together; it rejects frames without exactly two pair members.

Both actions take the same complete `orbit` record as `set_body_orbit`. The resulting body and frame records are validated together before they are committed.

## Nested record shapes

`spin` has this shape:

```json
{
  "pole_system": [0.0, 0.0, 1.0],
  "angular_speed_rad_s": -0.00001,
  "phase_at_epoch_rad": 0.0
}
```

The pole must be a unit vector in system coordinates. The angular speed is signed radians per second; the phase is radians at simulation time zero.

`orbit` has this shape:

```json
{
  "semi_major_axis_m": 149597870700.0,
  "eccentricity": 0.0167,
  "inclination_rad": 0.0,
  "longitude_ascending_node_rad": 0.0,
  "argument_of_periapsis_rad": 0.0,
  "mean_anomaly_at_epoch_rad": 0.0,
  "mean_motion_override_rad_s": null
}
```

Distances are meters and angles are radians. Eccentricity must be finite and in `[0, 1)`. A `null` or omitted `mean_motion_override_rad_s` derives the mean motion from Kepler's law; a supplied value is a signed angular rate in radians per second.
