# crates/tessera-app/tests/preferences/preferences_flow

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Preferences announcements, HUD flags and the model snapshot. Included by `tests/preferences/preferences_flow.rs` (target `preferences`).

## Key Files
| File | Description |
|---|---|
| `changes.rs` | Preferences change dispatch tests. |
| `fresh_load.rs` | A settings change leaves the running session equal to one started from the saved file. |
| `unsaved.rs` | Each change of the window with a save that fails: a new `PreferencesChange` must join one of its lists. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test preferences preferences_flow::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
