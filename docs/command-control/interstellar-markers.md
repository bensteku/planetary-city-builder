# Interstellar marker query

`game.markers` returns read-only presentation state and a bounded page of marker derivation data. It does not expose ECS entity IDs or mutate selection.

```json
{
  "schema_version": 7,
  "marker_start": 0,
  "marker_count": 32
}
```

`marker_start` defaults to `0`. `marker_count` defaults to `32` and must be from `1` through `128`. Pages follow the stable `SystemId` order used by the generated catalog. A start equal to the marker count returns an empty page; a larger start is rejected. `next_start` is a numeric offset when another page remains, otherwise `null`.

Optional `measure_pick_at_view_center: true` runs one read-only hit test through the active interstellar camera at its logical viewport center. It returns `pick_probe` with the selected ID and elapsed CPU time; it does not change selection. The default is `false`, and the option is rejected outside interstellar view. This probe uses the same bounded picker as pointer input and supports repeatable 32/1,024-system profiling without injecting operating-system pointer events.

The result includes `view_mode`, nullable numeric `selected_system_id`, the generated catalog system count, the number of systems with a valid selectable marker derivation, `marker_envelope_radius_display_units`, `background_star_point_cue_diameter_px`, `distance_mapping`, `camera_reference_plane`, `camera_catalog_fit_fraction`, `pulsar_beam_presentation`, and `camera`. The current envelope radius is 0.57 display units (`DU`); the background star point cue is 1 pixel in diameter. Marker size in pixels depends on camera distance and viewport projection. `distance_mapping` reports the dimensionless presentation scale, reference distance in meters, mapped display units at that reference distance, and the maximum mapped radial distance. The current scale is 3.0× the base mapping: 1 parsec maps to 30 DU and the radial cap is 30,000 DU. `camera_reference_plane` is `fixed_galactic_xy`. Camera yaw is measured in the Galactic XY plane from +X toward +Y; pitch is elevation above that plane, and +Z is camera up. The startup pose places the camera on the anti-core side at 20 degrees elevation, facing toward Galactic +X and down toward the region. The region's long axis targets +Y, so it runs left-to-right in this view. `camera_catalog_fit_fraction` reports the dimensionless fraction of the full mapped catalog extent used by the initial camera fit; its current value is 0.80, so the outer catalog edge may start outside the view and is reachable by panning. The camera is `null` until its pose has been initialized; otherwise it reports `target_display_units_from_catalog_center`, `yaw_rad`, `pitch_rad` and `distance_display_units`. The target uses display units relative to the mapped catalog center.

`pulsar_beam_presentation` reports the interstellar neutron-star beam's local rendered extent in central-object body radii and dimensionless scales applied to the generated pulsar profile's propagation delay and beam irregularity. The current values are 18.0 body radii, 0.10 and 0.20. The active system's neutron-star beam presentation is unchanged.

Each marker reports its stable system ID, mapped display-unit position relative to the starfield origin, system-to-starfield orientation, composition mode, and center components. Each center reports its stable `BodyId` string, body kind, appearance profile version and seed, physical radius in meters, derived display color in sRGB, and dimensionless marker-envelope offset and radius fraction. A single center uses the full 0.57 DU envelope; binary and triple centers use 0.40 of the envelope per object. The rendered centers use the same seeded surface material and stellar atmosphere builders as the active system view, with the system composition compressed into the marker envelope. Marker meshes and their atmosphere children share the interstellar render layer, so they are absent from system view. Picking uses the rendered center entities' stable IDs. The selected system uses the existing yellow selection ring in the dedicated interstellar UI overlay pass; system orbit and habitability overlays are absent from this view.

`development_profile` reports the latest catalog preparation and ECS spawn-command construction times, proxy/material counts, and the last and maximum pointer-pick time with its sample count. `pick_probe.elapsed_ms` is the optional live picker measurement. These CPU timings do not separate GPU draw time; `game.performance` provides total frame-time samples for the rendered workload.

## Selection actions

`select_system` accepts the numeric `system_id` of a generated marker and requires the interstellar view. It changes the selected system identity and shows the UI-layer ring. `clear_system_selection` clears the marker selection and is idempotent. Pointer clicks submit these same typed actions; an empty-space click submits the clear action. Offline scenario steps and `game.action` use the shared action validator and executor. Following a selection with `set_view_mode: system` installs the selected catalog record as the active system and updates its starfield observer localization. The handoff is immediate; simulation time is preserved. Returning to interstellar view keeps the selection available.

In interstellar view, left-button drag orbits, right-button drag pans, and the mouse wheel zooms. These gestures submit the shared `orbit_camera`, `pan_camera` and `zoom_camera` actions. `game.action` and `game.run_scenario` use those same camera actions, and `game.markers.camera` reports their resulting pose.

The selected system identity is independent from the system view's selected body, so it remains available after entering the selected system. A catalog rebuild clears it only when the selected system no longer has a marker.
