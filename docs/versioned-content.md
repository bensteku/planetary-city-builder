# Versioned game content

This register tracks game-owned version markers for generated world data, algorithms, presentation profiles, reference tables, data formats, and command protocols. Every listed item is currently at version 1. These values identify the current development behavior; they do not promise stable output or compatibility with earlier development versions.

The project owner must explicitly sanction and order a version bump. While the game is far from release or a stable beta candidate, algorithms, procedures, settings, reference data and concrete content may change under the current version. Do not bump a version just because its output changes.

## Current versions

| Content | Version identifier | Current value | Tracks |
|---|---|---:|---|
| System generation | `GENERATION_VERSION` in `src/universe/model/constants.rs` | 1 | Generated star systems and celestial-body data. |
| Global universe generation | `GLOBAL_UNIVERSE_GENERATOR_VERSION` in `src/universe/global.rs` | 1 | Generated global catalog behavior. |
| System-position distribution | `SYSTEM_POSITION_DISTRIBUTION_VERSION` in `src/universe/global/generation.rs` | 1 | Placement distribution for generated systems. |
| Global seed domains | `SYSTEM_ID_DOMAIN_VERSION`, `SYSTEM_CONTENT_DOMAIN_VERSION`, `SYSTEM_PLACEMENT_DOMAIN_VERSION`, `SYSTEM_POSITION_FRAME_DOMAIN_VERSION`, `PLAYABLE_REGION_DOMAIN_VERSION`, and `STARFIELD_DATA_DOMAIN_VERSION` in `src/universe/global/generation.rs` | 1 each | Independent stable random streams used by global generation. |
| Starfield generation | `STARFIELD_GENERATOR_VERSION` in `src/starfield/generation.rs` | 1 | Synthetic background-star generation. |
| Starfield population fit | `STARFIELD_POPULATION_FIT_VERSION` in `src/starfield/generation/population_fit.rs` | 1 | Embedded fit used to choose synthetic background-star properties. |
| Habitability screening | `HABITABILITY_SCREEN_ALGORITHM_VERSION` in `src/universe/model/habitability.rs` | 1 | Stored screening results and their interpretation. |
| Minor-body shape generation | `MINOR_BODY_SHAPE_GENERATOR_VERSION` in `src/universe/model/constants.rs` | 1 | Seeded minor-body morphology descriptors and meshes. |
| Ring profiles | `RING_PROFILE_VERSION` in `src/universe/model/rings.rs` | 1 | Generated ring profile records. |
| Stellar reference data | `STELLAR_REFERENCE_DATA_VERSION` in `src/universe/model/stellar_population.rs` | 1 | Embedded stellar tables and interpolation behavior. |
| Name-list JSON format | `NAME_LIST_SCHEMA_VERSION` in `src/universe/naming/schema.rs` | 1 | Structure and meaning of editable name-list files. |
| Name assignment | `NAMING_ALGORITHM_VERSION` in `src/universe/naming/assignment.rs` | 1 | Name selection and draw behavior. |
| Generated-system snapshot format | `GENERATED_SYSTEM_SNAPSHOT_SCHEMA_VERSION` in `src/universe/snapshot.rs` | 1 | Development snapshot serialization and validation. |
| Development action protocol | `ACTION_SCHEMA_VERSION` in `src/presentation/actions/action.rs` | 1 | Request and response schema for the allowlisted `game.*` development API. |
| Central-object presentation | `CENTRAL_OBJECT_PRESENTATION_VERSION` in `src/presentation/scene/appearance/central_object.rs` | 1 | Central-object presentation profile output. |
| Star presentation | `STAR_PRESENTATION_VERSION` in `src/presentation/scene/appearance/star.rs` | 1 | Star presentation input and activity profile output. |
| Star visual profile | `STAR_VISUAL_PROFILE_VERSION` in `src/presentation/scene/appearance/star_profile.rs` | 1 | Derived renderer-facing star variation. |
| Surface appearance | `SURFACE_APPEARANCE_VERSION`, `GAS_GIANT_APPEARANCE_VERSION`, and `BROWN_DWARF_APPEARANCE_VERSION` in `src/presentation/scene/appearance/surface.rs` | 1 each | Planetary, gas-giant, and brown-dwarf surface profile output. |

Appearance seed-domain IDs are stable identifiers, not version markers: they keep independent visual random streams distinct and should remain stable when appearance algorithms change under v1. The JSON-RPC transport identifier (`2.0`) is an external standard; `ACTION_SCHEMA_VERSION` tracks the game-owned request and response contract carried over it. Rust, Bevy, dependency, and package release versions follow their own pinning and release policies and are outside this register.

## Version changes

When the owner orders a version bump, update the relevant source constant, serialized fixtures, command scenarios, scripts, documentation examples, and this register in the same change. Remove obsolete compatibility branches only when the ordered change includes that cleanup. Keep algorithm, settings, content, and protocol edits under the current version unless the owner explicitly orders a bump.
