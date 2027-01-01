# Global systems, starfield and interstellar view

## M1 baseline

The system view renders a deterministic synthetic background population, Sol, a diffuse Milky Way, selected galaxy and nebula fixtures, star-cluster points and foreground dust masks. The point population is fitted from aggregate Gaia observations for visual variety; it is not a complete stellar census. Fixture records remain separate from synthetic-star identities. Background sources are visual data and cannot be selected as generated systems or travel targets.

The startup profile uses a spherical playable region with a 10 pc radius, a 5 pc background gap, a 15 pc–100,000 pc source-distance envelope and 148,000 generated candidates. These are accepted provisional defaults for later playtesting, not world limits. The field is currently generated at application startup and the active-system observer uses a prototype origin. The implemented baseline and caveats are summarized in the [M1 final report](../milestones/M1-final.md).

## M2 ownership and localization

The global state is the primary owner of the complete generated system catalog. Each system entry has a stable domain identity, complete generated data and a separate global/interstellar position and orientation. System-local physical coordinates and global/interstellar localization are independent frames; they are not converted into each other and global placement does not rewrite local orbital records. See the [M2 final brief](../milestones/M2-final.md) for the accepted ownership and navigation contract.

Global generation owns the system collection, starfield data and Earth-relative playable-region placement with its spherical exclusion area. System records are reconstructed from the world seed and normalized settings using stable identities and independent seed domains, so unrelated generation order does not reshuffle existing systems or background sources. Runtime state retains complete generated system properties; whole-game serialization remains deferred. Detailed render entities are prepared for the active or approaching system, with a small scene cache optional. The M1 single-system prototype's zero-origin observer is not the M2 data model.

While viewing a system, supply its global/interstellar position and orientation to the local starfield input so the background corresponds to that location. In the interstellar view, system markers reuse the same central-body appearance definitions as system view, scaled for presentation. Compress multi-body spacing when it fits; otherwise choose a deterministic dominant representative. Markers remain distinct from synthetic stars and fixtures, and only generated-system identities are system-navigation targets. Cue size and distance compression are presentation mappings, not global coordinates.

M2 added interstellar selection and system transitions plus queries for global state, system identity, localization and current view. Navigation locks to the selected system during approach and releases the target after returning to interstellar view. Since system-local and interstellar coordinates are independent, the transition preserves screen-space position and apparent size at camera handoff. The current diffuse Milky Way and galaxy meshes remain background presentation in the system scene; a navigable galaxy view remains deferred. Returning to a system preserves its global identity and location.

The steady interstellar camera and sky presentation use the fixed Galactic frame. Do not orient the Milky Way band or distant starfield cues by the active system's generated localization; the band should remain aligned with the default camera's apparent left-right direction after global regeneration. During system transitions, retain the source or target system orientation used by the camera bridge until the transition settles.

## Coordinate and generation rules

- Store global system locations as high-precision physical offsets in the fixed right-handed starfield orientation, in metres. Store orientation as a normalized system-to-global rotation. Keep system-local physical positions and global localization as separate values, with no conversion between their coordinate frames.
- Subtract global positions and apply orientation in high precision before converting to renderer coordinates. Apply interstellar distance compression only after authoritative localization is resolved; it must not change global positions.
- Derive global systems, synthetic background sources and fixtures from explicit seed domains and stable identities. Keep the aggregate observational fit local and versioned; there is no runtime online catalogue dependency.
- Preserve separate identities for generated systems, synthetic sources and fixed astronomical fixtures. Synthetic sources do not become systems when approached.
- Bound generation, memory, view-query and rendered-cue work. The global catalog accepts up to 1,024 systems under its configured preflight budgets, while the development default is 32. The 1,024-system catalog rebuild was release-profiled, but corrected central-object marker rendering was profiled only at 32 systems; see the [M2 final brief](../milestones/M2-final.md) for the measured limits.

## Main implementation areas

- Global starfield positions, fixture definitions and population generation: [`src/starfield.rs`](../../src/starfield.rs), [`src/starfield/`](../../src/starfield/).
- Active-view transform and point-source presentation: [`src/presentation/scene/starfield_view.rs`](../../src/presentation/scene/starfield_view.rs), [`src/presentation/scene/screen_space_cues/`](../../src/presentation/scene/screen_space_cues/).
- Diffuse galaxy, nebula and dust presentation: [`src/presentation/scene/starfield_layers.rs`](../../src/presentation/scene/starfield_layers.rs), [`src/presentation/scene/milky_way.rs`](../../src/presentation/scene/milky_way.rs), [`src/presentation/scene/other_galaxies.rs`](../../src/presentation/scene/other_galaxies.rs), [`src/presentation/scene/nebulae.rs`](../../src/presentation/scene/nebulae.rs).
- Shared development actions and inspection: [`docs/command-control.md`](../command-control.md).

## Local exposure and black-hole disk

The system-view starfield dims in response to camera-visible foreground sources. Black holes with accretion disks contribute the disk's presentation luminosity and projected display extent to the exposure proxy. The named black-hole presentation scenario measured between about 34,500 and 77,600 pressure at overview, depending on camera distance. The previous reference of 96 pushed the gain to its cull floor. The provisional reference is now 8,192, retaining background points in that scenario while allowing close, bright sources to reduce or cull them. `game.inspect.presentation.starfield_exposure` includes the gain, pressure and count of background cues emitted after the fade threshold.

The accretion-disk shader ray-marches disk emission and uses an approximate bent path to shape the visible disk and event-horizon shadow. A separate HDR screen-space pass now applies an Einstein-like radial mapping to the completed system-camera image, so opaque planets, stellar surfaces, point-source cues and diffuse starfield layers all bend together around the nearest visible black hole. The pass reads the camera's opaque depth prepass and leaves opaque foreground pixels unchanged. Its dark-core mask preserves the event-horizon shadow, and the Einstein-like radius is capped at 0.12 normalized viewport-height units; the distortion fades out at 3.8 times that radius. Selection and orbit gizmos render through a second, unwarped camera. Both the lens pass and depth prepass are active only while a black-hole lens is visible.

This remains a screen-space approximation, not a physical ray solution; transparent foreground structures can bend with the background, and only the nearest visible black hole contributes a lens. The black-hole disk ray-march was reduced from 128/192 to 64/48 outside/inside volume samples, with its oversampling multiplier reduced from 1.35 to 1.15. This trades fine disk integration detail for a lower close-view GPU workload. These values have not been profiled on representative hardware.
