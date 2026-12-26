# crates/tessera-settings/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Contract tests of the settings model. `Cargo.toml` sets `autotests = false`; the targets are `settings` (`tests/settings.rs`), which declares its modules with `#[path]`, and `profiles` (`tests/profiles.rs`).

## Key Files
| File | Description |
|---|---|
| `settings.rs` | Test target; lists the modules below. |
| `profiles.rs` | Test target: profile name grammar, priority range, closed overlay keys and shared numeric bounds. |
| `accelerators.rs`, `chords.rs`, `shortcuts.rs`, `defaults.rs` | Accelerator syntax, `parse_chord` error variants, shortcut resolution, default bindings. |
| `accent.rs`, `theme_preference.rs`, `language_preference.rs` | Accent defaults and `#rrggbb` reading, theme names with `Auto` fallback, stored `language` against shipped locales. |
| `validation.rs` | Accepted ranges: ends valid, values just outside refused. |

## For AI Agents

### Working In This Directory
A new test file must be a `[[test]]` target in `Cargo.toml` or be added to `settings.rs` as `#[path = "<file>.rs"] mod <file>;`, otherwise it never runs. No filesystem, temp directory or environment access.

### Testing Requirements
`cargo nextest run --locked -p tessera-settings --test settings --test profiles`.

### Common Patterns
Assert on error variants, not prose.

## Dependencies

### Internal
`tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
