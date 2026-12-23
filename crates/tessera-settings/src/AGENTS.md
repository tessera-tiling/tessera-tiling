# crates/tessera-settings/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The pure settings model: the `Settings` snapshot, typed preferences, defaults and numeric limits, floating-rule models and shortcut bindings. No YAML, no file I/O, no platform code.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and re-exports (`FloatingBundle`, `RemovedFloatingRule`, `StoredValue`, `Settings`, `UndecodableSection`, limits). |
| `settings.rs` | `Settings` snapshot and `UndecodableSection`. |
| `preferences.rs` | `Preferences`, the stored user preferences, and their defaults and validation errors. |
| `profiles.rs` | Context profiles: `Profile`, its conditions and the closed overlay of base keys, with validation. |
| `limits.rs` | Defaults, numeric bounds and stored keys (`unsigned_bounds`, `float_bounds`). |
| `floating.rs` | `FloatingBundle`, `StoredValue`, `RemovedFloatingRule`. |
| `shortcuts.rs` | `Bindings`, `KeyBinding`, chord parsing (`ChordError`), accelerator rules (`InvalidAccelerator`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `preferences/` | `Preferences`, closed-choice enums, language and overflow policy (see `preferences/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- No file, YAML, `std::env`, platform `cfg` or toolkit type; storage keys exist here only as spellings.
- A default that is also a tiling rule stays a `tessera-core` constant and is referenced here.
- Errors are `thiserror` enums mapped to catalog ids by callers.

### Testing Requirements
`cargo nextest run --locked -p tessera-settings` (test targets `settings` and `profiles` in `../tests/`).

### Common Patterns
Validation is pure and deterministic; bounds are looked up through `unsigned_bounds` and `float_bounds`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`.

### External
`serde`, `strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
