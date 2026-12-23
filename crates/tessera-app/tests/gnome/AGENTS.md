# crates/tessera-app/tests/gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
GNOME integration tests: extension handling, indicator channel, wiring, degraded preferences and debug info. Included by `tests/gnome.rs`.

## Key Files
| File | Description |
|---|---|
| `gnome_extension.rs, gnome_contracts.rs, gnome_wiring.rs, gnome_integration.rs, gnome_indicator_channel.rs, gnome_debug_info.rs` | Extension and indicator contracts, wiring and debug info. |
| `gnome_degraded_preferences.rs` | Degraded preferences. |
| `rerun.rs` | Helper: runs a test again in a child process with a fake Shell socket and the shipped extension in private directories. |

## For AI Agents

### Working In This Directory
Live GNOME Shell tests and the libadwaita test are in `../smoke_gnome/`. The extension is never installed in the user's session.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test gnome`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
