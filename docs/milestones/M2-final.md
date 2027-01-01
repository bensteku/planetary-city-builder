# M2 final brief — interstellar state and system navigation

**Status:** M2 is closed. The owner accepted the interstellar view and its system transitions as a polished, usable feature. M2.5 was not formally started as a separate milestone; its intended end-to-end outcomes are covered by the integrated work and owner review, so no standalone implementation cycle remained.

## Vision and delivered experience

M2 makes interstellar space a navigable view of generated systems, not a separate set of destinations detached from the system simulation. A visible system marker represents the system that will actually be entered. Selection and travel preserve its stable identity, global location, generated contents, and current-time orbital state. Returning to interstellar space restores the same view and target context.

System-local physical coordinates and global/interstellar coordinates remain independent. They do not form one enormous physical transform. Instead, staged presentation and a camera bridge preserve screen position, apparent size, orientation, and starfield continuity while the active scene changes. The implementation is allowed to use different render representations at each scale, with fades and reveal timing hiding the handoff while keeping the destination legible.

## Durable architecture

- `GlobalUniverse` owns the world seed, normalized settings, starfield inputs, playable-region placement, and complete generated system records. Each record has a stable `SystemId`, its own localization and orientation in the global frame, and unchanged system-local orbital data.
- Catalog slots use separate, versioned seed domains for identity, system content, localization, region placement, and background sources. Rebuilding with the same seed and settings reproduces the catalog; changing population size does not reshuffle unrelated slots.
- The development startup has 32 systems: the M1 showcase, a deterministic black-hole showcase, and 30 ordinary generated systems. The hard catalog limit is 1,024, further constrained by retained-memory and deterministic-work preflights. Detailed render scenes remain limited to the active or approaching system.
- Interstellar markers are derived from generated catalog records and carry stable system IDs. They reuse central-object appearance inputs from system view and compose multi-center systems within a bounded display envelope. Synthetic background stars and named fixtures remain separate, non-selectable sources.
- Global positions are resolved at high precision before distance compression and renderer conversion. The current seeded playable-region distribution is a flattened ellipsoid, oriented mostly in the Galactic plane with its long axis along Galactic +Y. These are presentation and generation choices; they do not rewrite system-local physics.
- Global simulation time continues across scene replacement and view transitions. Entering a system reconstructs its detailed scene from the selected catalog record at the current clock time; whole-game save/load and persistent edits to unloaded systems remain outside M2.

## Navigation and presentation contract

- `M` requests the animated transition to the opposite view. Explicit `set_view_mode` actions keep their immediate default and can request the same animated path. The shared typed action path is also used by ordinary controls, offline scenarios, and the optional loopback development API.
- Interstellar wheel navigation acquires and locks a generated system at the threshold. A manual selection takes precedence; automatic acquisition uses projected screen-space proximity with stable tie-breaking. Crossing the threshold starts the same timed transition as `M`. The reverse threshold starts the return transition after the system camera is back at its fitted overview. `M` can reverse travel in progress.
- The locked system's marker, saved interstellar camera pose, and global orientation define the bridge. Off-center targets move smoothly toward the system-view center; the central representation matches position and apparent size at the handoff; the starfield follows the source-to-target path. Returning restores the saved interstellar pose.
- System overview zoom is fitted to the generated system extent with a small buffer. Manual and click focus can reach close minor-moon views; adaptive mode keeps physical and presentation scale changes synchronized. Scale modes remain a system-view preference: interstellar view forces adaptive mode, and the preferred mode is restored after system entry settles. Scale-mode changes are interpolated over one second of presentation time. Compact objects and other special objects retain subpixel visibility cues where their physical projection would otherwise disappear.
- Secondary system content follows transition progress. Bodies, minor moons, rings, accretion disks, beams, and orbit indicators reveal or fade out at staged points and reverse with travel. Neutron-star beams use a diminished interstellar representation; neutron-star accretion disks are omitted from that representation. Black-hole disk rendering uses a dedicated interstellar proxy and the system-view effect is aligned through the transition.
- When returning from a close system view, the three established phases remain distinct: camera pullback to overview, forced adaptive-mode transition, then the interstellar animation. The adaptive transition begins when the overview pullback reaches 90% progress, and the interstellar animation begins when the adaptive transition reaches 90%. This reduces the gaps without merging the three behaviors into one animation.

Transition direction, progress, lock target, selection provenance, catalog settings, and relevant tuning remain inspectable through bounded queries. The optional development HTTP interface exposes only the allowlisted `game.*` contract.

## Bounds, performance evidence, and limits

Population validation includes a 4 GiB estimated retained-record limit and a 17-billion-unit deterministic-work limit. On the recorded Ryzen 7 9800X3D system, an isolated 1,024-system catalog profile retained 580 MiB of record-vector capacity and reached a 586.9 MiB private-memory high-water mark. A release game rebuild with the starfield and active scene took 15.89 seconds for generation and 0.57 seconds for scene replacement, producing a 16.55-second maximum frame; process memory peaked at 2,251 MiB private and 1,340 MiB working set. Ordinary frame pacing resumed afterward. This is a synchronous rebuild path and remains a material hitch at the hard maximum. Routine development startup therefore uses 32 systems. The profile does not establish current renderer cost at 1,024 markers: the corrected central-object renderer was profiled at the 32-system default, and GPU cost was not isolated.

The feature is complete at the current scope. A navigable galaxy map, whole-game serialization, colony gameplay, and changes to unloaded systems are not part of M2.

## Verification record

M2 recorded passing focused deterministic catalog, localization, query, marker, and transition checks, plus development-control compile/build checks at the corresponding implementation stages. Earlier broad test runs recorded four failures in existing system-generation/classification fixtures. They were outside the focused M2 catalog assertions, but no claim is made here that a final full-suite run resolved them. The owner has since reviewed and accepted the rendered interstellar/system experience, including the final overlapping return phases. No new code verification was run for this documentation-only closeout.

## Implementation map

| Responsibility | Main implementation |
|---|---|
| Catalog ownership, stable IDs, generation, and validation | [`src/universe/global.rs`](../../src/universe/global.rs), [`src/universe/global/`](../../src/universe/global/) |
| Shared actions and catalog/performance inspection | [`src/presentation/actions/action.rs`](../../src/presentation/actions/action.rs), [`src/presentation/scene/action_execution.rs`](../../src/presentation/scene/action_execution.rs), [`src/presentation/remote/global_universe.rs`](../../src/presentation/remote/global_universe.rs), [`src/presentation/remote/performance.rs`](../../src/presentation/remote/performance.rs) |
| Marker derivation, rendering, selection, and locking | [`src/presentation/scene/interstellar_view/`](../../src/presentation/scene/interstellar_view/), [`src/presentation/scene/appearance/central_object.rs`](../../src/presentation/scene/appearance/central_object.rs) |
| Camera bridge, starfield path, and transition reveal | [`camera_bridge.rs`](../../src/presentation/scene/interstellar_view/camera_bridge.rs), [`starfield_transition.rs`](../../src/presentation/scene/interstellar_view/starfield_transition.rs), [`transition_reveal.rs`](../../src/presentation/scene/interstellar_view/transition_reveal.rs), [`src/presentation/scene/transition_blend.rs`](../../src/presentation/scene/transition_blend.rs) |
| Adjacent return phases and preferred scale mode | [`src/presentation/scene/action_execution/transition_gate.rs`](../../src/presentation/scene/action_execution/transition_gate.rs), [`src/presentation/display_scale/mode_transition.rs`](../../src/presentation/display_scale/mode_transition.rs) |
| Action and inspection contracts | [`docs/command-control.md`](../command-control.md), [`docs/command-control/actions/navigation.md`](../command-control/actions/navigation.md), [`docs/command-control/actions/global-universe.md`](../command-control/actions/global-universe.md), [`docs/command-control/global-universe.md`](../command-control/global-universe.md) |
