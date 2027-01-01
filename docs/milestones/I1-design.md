# I1 design sketch — beta UI and naming

**Status:** Design sketch; the bottom bar, provisional stored names, and first system/body name-indicator slice are implemented. The remaining I1 scope is still planned. I1 follows closed M2 and precedes M3. It does not change M3's planetary-surface goals.

## Intent

I1 is a fast, usable UI prototype for exploring the game's information hierarchy and visual composition. It is not a complete or final game UI. The visual treatment may be replaced during later UI work, while the implementation should keep game state, UI presentation, and user actions cleanly separated so useful behavior can be extended.

I1 also introduces the first slice of a general object-naming capability. The design should accommodate future object kinds without requiring I1 to implement every future naming rule.

## Scope

### Global interface

- A top and/or bottom HUD showing simulation time and providing time controls.
- A location and focus indicator that distinguishes the current view/location from a selected or locked target.
- Controls for supported presentation actions, including display scale, indicator visibility, and the habitability overlay.
- Main-menu or other main UI surfaces above world presentation.

### Object-bound information and labels

- A body-bound pop-up that presents a selected or focused object's available physical data. The initial property set and exact focus trigger remain open.
- Name indicators for generated systems in the interstellar view and generated bodies in system view. The initial body scope includes every current `BodyKind`.
- Labels and pop-ups follow their object's projected screen position, remain above world objects, and appear beneath the main UI.
- Indicators fade as their visibility or relevance changes and avoid overlapping one another. The placement and fade rules are provisional and need review in representative scenes.

### Naming behavior

- Systems and bodies carry stored names in the domain model. Generation assigns names from the validated local catalog using weighted eligible lists and entries; targets without an available name retain their stable-ID placeholder. Inspection exposes the stored fields. Rename actions remain planned for I1 and are not implemented yet.
- Name lists are general sources that can apply to current and future object kinds. I1 uses them for systems and their bodies.
- Lists are stored in editable local JSON files and discovered by the game. Version 1 of the format and condition variables are specified in [name-list files and conditions](../design/name-list-format.md).
- Conditions may apply to a list, a list section, or an individual entry. I1 supports system/body scopes, every current body kind, and CEL predicates over the documented naming target fields. Later fields can be added as generation data supports them.
- Generated default names are reproducible from the same generation seed and config, name-list data and draw policy. Naming uses stable per-target streams in a separate seed domain so name changes do not perturb physical world generation. `unique` is the current default policy; `allow_redraws` permits repeats, while unique-mode shortages retain ID placeholders.
- The prototype UI supports renaming any in-scope system or body. Name edits are session-only; there is no save-game serialization in I1. Regenerating a system reruns its name generation and discards edits within that system. Rebuilding the global universe reruns name generation for the catalog and discards all name edits.
- Whether players can select active lists globally or per system through the I1 UI remains open.

## Artistic direction

**DECIDED — broad visual reference.** I1 takes its broad interface inspiration from the futuristic, slightly blocky UI language of *Mass Effect 2*. The intended feel uses angular frames and tabs, compact technical panels, callout lines, dark rust-brown surfaces, warm orange emphasis, and restrained glow. The interface should feel like instrumentation for a planetary-scale operation rather than a combat HUD. Use the reference for mood and visual grammar; create original layouts, iconography, assets, and component geometry for this game.

- Orange is the primary interface accent for focus and interaction. Rust-brown tones provide panel surfaces and depth. Green indicates active or available states; it should not also imply unrelated meanings such as safety or health by default.
- Use warm, high-contrast text for readable labels and measurements. A geometric display style can distinguish headings and short identifiers, while longer descriptions and physical data need a clear, legible text face and aligned units.
- Keep the persistent HUD restrained so it leaves the planetary and system views visible. Larger framed panels suit object information and menus. Glow and technical texture should emphasize selected or changing elements, not cover every surface.
- Treat the bottom bar as I1's first concrete style specimen and a guide for other UI elements. Reuse its dark translucent rust surfaces, more solid layered borders, asymmetric edge highlights, warm orange emphasis, and restrained technical texture. Adapt the frame proportions and emphasis to each element's role rather than repeating the bottom bar's exact layout everywhere.
- Represent colors through semantic palette roles rather than scattered literal values. I1 needs developer-configurable roles for iteration; a later player-facing setting can expose palette customization without changing the meaning of UI states.
- Future loading screens may present in-world technical systems and processes, such as orbital schematics, planetary sections, terrain generation, or utility networks. This is a visual direction for later work, not an I1 implementation item.

Exact color values, typography, panel proportions, surface opacity, and effect intensity remain open for iteration.

## Rendering and presentation direction

Bevy `RenderLayers` route renderable entities to cameras; they do not define a general UI draw order. Bevy UI nodes target a camera through the UI camera mechanism. The top-level HUD, menu, name indicators, and body pop-up should use screen-space UI composition, with object positions projected into the chosen UI view. They should render after world post-processing and above world geometry, while the main UI is stacked above object indicators.

This puts I1 labels outside black-hole lensing and means they do not need the M2 world-occlusion proxy path used by orbit annotations. Existing world-occluded annotations retain their current policy. Camera targeting and ordering must be checked through system/interstellar transitions before settling the exact pass structure.

The project enables Bevy 0.20.1's 3D and UI feature sets. UI roots should target an explicit camera when relying on a particular composition order.

The current name-indicator prototype uses screen-space plates with the bottom bar's rust/orange treatment and a green active state. Selected system/body labels bypass the size gate and sort first; other labels fade in at an 11 px projected diameter and remain eligible until they fall below 7 px. The layout tries above, right, left, and below positions in that order, rejects overlaps, and caps each view at 48 visible labels. Fades take about 0.22 seconds. These are reviewable prototype values; tune priorities, thresholds, placement, and capacity after checking representative views.

## Domain and code boundaries

- Naming rules, list data, deterministic default assignment, and session rename state belong outside UI layout code. Names use stable domain identity (`SystemId`, `BodyId`, or a suitable typed identifier), not transient ECS entity handles or Bevy's debug `Name` component.
- The UI reads presentation-ready state and submits typed game actions. It must not mutate authoritative resources directly.
- Existing pause, simulation-speed, scale, overlay-visibility, and habitability actions should be reused. Renaming must use the shared typed action/query contract and the allowlisted development API. List-selection actions must use the same path if list selection enters I1 scope.
- Name queries should report the effective displayed name for a stable object ID, including any session rename. Any other supported naming state must also be inspectable through the shared query contract.
- Keep the UI module focused on layout, visual state, projection of object anchors, and interaction dispatch. Keep naming data and matching independent of Bevy UI entities where practical.

## Acceptance criteria

1. The HUD, location/focus indicator, body information pop-up, system labels, and body labels are demonstrable in their applicable views.
2. Controls for supported game behavior use the shared action path and reflect the resulting state. Name edits are available through that same action/query boundary.
3. With the same startup seed, generation config, name-list data and draw policy, generated default names reproduce across launches. Name edits work for the current session without save files.
4. Object indicators render above world objects and below the main UI, remain legible across system/interstellar transitions, and fade without persistent overlap or rapid flicker in the reviewed scenes.
5. Layout and indicator placement remain usable through viewport resizing and at the prototype's supported display scale.

## Open decisions

- Exact palette values, typography, panel proportions and opacity, effect intensity, and final interaction styling.
- Exact physical data shown in the body pop-up and whether focus comes from selection, hover, or both.
- Whether list selection is global or per system, and rename input validation.
- Label priorities, fade thresholds, overlap policy, and a representative maximum indicator count.

## Boundaries

I1 is not a final UI system, save/load milestone, city/building naming rollout, loading-screen implementation, or planetary-surface implementation. The naming data model should leave those future object kinds possible, but they are not required to appear in the prototype.

The detailed rendering guidance remains in [rendering and navigation](../design/rendering-and-navigation.md), the name-list format is defined in [name-list files and conditions](../design/name-list-format.md), and shared action requirements remain in [technical architecture](../design/technical-architecture.md#84-shared-action-and-scripting-interface-decided).
