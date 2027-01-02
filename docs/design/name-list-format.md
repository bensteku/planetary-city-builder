# Name-list files and conditions

## Status and scope

This document defines version 1 of the editable name-list format and its condition language. Lists are JSON documents discovered from a local folder. Conditions use CEL (Common Expression Language), compiled and type-checked when a catalog is loaded. Generation assigns eligible names from the loaded catalog; UI list selection remains future work, so all valid top-level JSON files in the catalog participate.

The file schema is versioned independently from the naming algorithm and the CEL implementation. A file's `schema_version` describes its JSON structure and weight semantics. `condition_language` identifies the expression syntax.

Bundled examples are [Roman Mythology](../../assets/namelists/roman-mythology.json), with sections for systems, gas giants, moons and stellar kinds, and [Anglo-American Frontier](../../assets/namelists/anglo-western-frontier.json), with historical, maritime and cultural sections.

## Discovery and validation

`NameListCatalog::load_from_dir` reads top-level files with a `.json` extension, in path-sorted order. Other files and subdirectories are ignored. The resulting catalog sorts lists by their stable `id`; file-system enumeration order does not affect it. Duplicate list IDs reject the catalog.

The loader rejects malformed JSON, unknown fields, unsupported schema versions or condition languages, invalid identifiers and text, invalid scopes or weights, and CEL expressions that fail parsing or type checking. Diagnostics include the source file and the list, section, entry or modifier location where applicable. A catalog is returned only when all discovered JSON files are valid.

Limits in schema version 1:

- 256 JSON files per catalog.
- 2 MiB per file.
- 32 MiB total JSON input per catalog.
- 128 sections and 10,000 entries per list.
- 96 bytes per stable identifier.
- 128 Unicode scalar values per title or name.
- 2,048 UTF-8 bytes per CEL condition.

Identifiers start with a lowercase ASCII letter and contain only lowercase letters, digits, `.`, `_` or `-`. Titles and names must be trimmed, nonempty, free of control characters and within the length limit. Duplicate displayed names are allowed. Tags are normalized by removing all Unicode whitespace and lowercasing; normalized tags must be nonempty and unique within a list.

## JSON structure

Every field is strict: unknown fields are errors. A minimal list has this shape:

```json
{
  "schema_version": 1,
  "condition_language": "cel",
  "id": "outer-world-myths",
  "title": "Outer World Myths",
  "tags": ["Mythological", "Outer Worlds"],
  "applies_to": {
    "object_kinds": ["body"],
    "body_kinds": ["gas-giant", "icy-moon"]
  },
  "list_weight": 1.0,
  "when": "target_object_kind == 'body'",
  "weight_modifiers": [],
  "sections": [
    {
      "when": "target_has_orbit && target_orbit_semi_major_axis_m > 1.0e12",
      "weight_modifiers": [
        {
          "when": "target_orbit_eccentricity > 0.2",
          "factor": 1.5
        }
      ],
      "entries": [
        {
          "id": "example-name",
          "name": "Example Name",
          "weight": 1.0,
          "when": "target_body_kind == 'gas-giant'",
          "weight_modifiers": []
        }
      ]
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `schema_version` | Required integer. Version 1 is the only supported value. |
| `condition_language` | Required string. Version 1 accepts `cel`. |
| `id` | Stable, unique catalog ID. |
| `title` | Human-readable list title. |
| `tags` | Optional string keywords. Loaded tags have all whitespace removed and are lowercased; duplicates after normalization are errors. |
| `applies_to.object_kinds` | Required nonempty subset of `system` and `body`. |
| `applies_to.body_kinds` | Optional subset of current `BodyKind` values. If present, `body` must be included in `object_kinds`; it filters body targets while an explicitly included system target still matches. An empty or omitted array allows every body kind in the chosen object scope. |
| `list_weight` | Positive finite base weight for choosing this list. Defaults to `1.0`. |
| `when` | Optional CEL Boolean condition for the whole list. Omitted means true. |
| `weight_modifiers` | Optional list-level conditional factors applied to `list_weight`. |
| `sections` | Required nonempty list of non-nested regions. Sections are identified by their position in the file. |
| `sections[].when` | Optional CEL Boolean condition for every entry in the section. |
| `sections[].weight_modifiers` | Optional factors applied to each eligible entry in the section. |
| `sections[].entries` | Required nonempty entry array. |
| `entries[].id` | Optional author-assigned ID, unique across the list. Use it when conditions need to refer to this entry. |
| `entries[].name` | Displayed name text. |
| `entries[].weight` | Required positive finite base entry weight. |
| `entries[].when` | Optional CEL Boolean condition for this entry. |
| `entries[].weight_modifiers` | Optional factors applied to this entry. |
| `weight_modifiers[].when` | Required CEL Boolean condition. |
| `weight_modifiers[].factor` | Required finite, nonnegative multiplier. Zero excludes the list or entry when its condition matches. |

At least one section and one entry per section are required. Base list and entry weights must be greater than zero. The parser assigns each entry a list-local runtime ordinal in document order; these ordinals are temporary and change when entries are inserted or reordered. Conditions must use authored IDs, qualified as `<list-id>/<entry-id>`, rather than runtime ordinals. All condition fields use the same expression environment described below.

## CEL condition language

Conditions are CEL expressions that must return `bool`. Use CEL's Boolean operators (`&&`, `||`, `!`), comparisons, parentheses, string equality, numeric arithmetic and membership (`in`) to express rules. The evaluator exposes a fixed set of typed variables and no custom functions, random values, file access, clock access, ECS state or mutation. Unknown variables and expressions with non-Boolean result types are rejected while loading the catalog.

The available variables are:

| CEL variable | Type | Meaning |
|---|---|---|
| `target_object_kind` | string | `system` or `body`. |
| `target_body_kind` | string | Serialized `BodyKind` in kebab case; empty for a system target. |
| `target_has_mass_kg` | bool | Whether `target_mass_kg` is present. |
| `target_mass_kg` | double | Mass in kilograms; zero when absent. |
| `target_has_radius_m` | bool | Whether `target_radius_m` is present. |
| `target_radius_m` | double | Radius in meters; zero when absent. |
| `target_has_luminosity_w` | bool | Whether `target_luminosity_w` is present. |
| `target_luminosity_w` | double | Luminosity in watts; zero when absent. |
| `target_has_orbit` | bool | Whether the target has an orbit. |
| `target_orbit_semi_major_axis_m` | double | Orbital semi-major axis in meters; zero when absent. |
| `target_orbit_eccentricity` | double | Dimensionless orbital eccentricity; zero when absent. |
| `used_entry_ids` | list of strings | Qualified authored IDs of entries already selected earlier in this system's naming pass. Entries without authored IDs are not included. |

For optional numeric attributes, guard comparisons with the matching presence variable. For example:

```text
target_object_kind == 'body' &&
target_body_kind == 'gas-giant' &&
target_has_orbit &&
target_orbit_semi_major_axis_m > 1.0e12
```

Conditions are compiled once during list loading and evaluated against an immutable target snapshot plus the current naming-history snapshot. Runtime expression errors are returned as naming errors; they are not treated as false or true. The evaluator validates that all provided numeric target values are finite.

For example, `!('outer-world-myths/example-name' in used_entry_ids)` is true until that authored entry has been selected. IDs are qualified by the top-level list ID, and explicit entry IDs must be unique across all sections in their list. A literal that does not match an authored ID never appears in `used_entry_ids`.

Standalone catalog eligibility queries evaluate with an empty `used_entry_ids` list. Generation supplies the accumulated history for the current system.

## Eligibility and weight semantics

For a target, a list is eligible when its typed `applies_to` scope matches, its `when` condition is true, its effective list weight is positive, and at least one entry remains eligible. A section's condition and an entry's condition must also be true for that entry to be eligible. Omitted conditions at every level mean true.

Each matching weight modifier multiplies the weight at its level. Multiple matching modifiers multiply together. List-level modifiers change the list's weight. Section and entry modifiers multiply the entry's weight. A zero result excludes the affected list or entry. Effective weights that overflow to a non-finite value are reported as errors.

Generation chooses an eligible list using the list weights, then an eligible entry within that list using its effective entry weight. This two-stage rule keeps a large list from gaining extra influence merely because it contains more entries. In `unique` mode, entries whose displayed text has already been used within the current system are removed before list weighting; lists with no remaining entries are excluded. `allow_redraws` leaves all eligible entries available on every draw. Uniqueness compares the displayed name text exactly. Separately, `used_entry_ids` records prior selections with authored IDs under either draw policy; conditions can use it to shape later entries based on source-entry history.

The system is named first, followed by its bodies in canonical generation order. Each target uses an independent RNG stream derived from the system seed, stable system ID, stable target ID and a naming-specific seed domain. Conditions that inspect `used_entry_ids` also depend on this deterministic assignment order. Name generation remains deterministic for the same generated target data, catalog data, generation policy and seed, without changing physical generation draws. The application loads the catalog once at startup; edit files and restart to apply changes. The default draw policy is `unique`; after eligible names are exhausted, the target keeps its existing stable-ID placeholder. The `allow_redraws` policy may reuse any eligible name.

If no list or entry is eligible for a target, the evaluator returns an empty result and generation keeps the stable-ID placeholder.

## Format evolution and test-bank rule

**Rule:** Every addition or semantic change to this format, including a new field, condition variable, supported CEL operation, scope value, weight rule or fallback behavior, must extend the naming test bank under `src/universe/naming/tests/`. Add positive and negative parser/evaluator cases for the new behavior, including invalid input where applicable. Update this document when the format changes. Keep in-development format edits under the current version; a version bump requires the project owner's explicit request.

Keep the CEL runtime behind the naming module. The serialized contract is this document's schema and declared target variables, not a crate-specific Rust type or AST representation.
