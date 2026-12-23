# crates/tessera-app/tests/preferences_flow

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Preferences announcements, HUD flags and the model snapshot. Own target (`main.rs`).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `changes.rs` | Preferences change dispatch tests. |
| `unsaved.rs` | Each change of the window with a save that fails: a new `PreferencesChange` must join one of its lists. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test preferences preferences_flow::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
