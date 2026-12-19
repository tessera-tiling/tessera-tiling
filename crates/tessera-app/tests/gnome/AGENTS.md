# crates/tessera-app/tests/gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
GNOME integration tests: extension handling, indicator channel, wiring, degraded preferences, debug info and live Shell tests. Included by `tests/gnome.rs`.

## Key Files
| File | Description |
|---|---|
| `gnome_extension.rs, gnome_contracts.rs, gnome_wiring.rs, gnome_integration.rs, gnome_indicator_channel.rs, gnome_debug_info.rs` | Extension and indicator contracts, wiring and debug info. |
| `gnome_adwaita_integration.rs, gnome_degraded_preferences.rs` | Libadwaita look and degraded preferences. |
| `gnome_*_live.rs` | Live tests against a real (headless or private) GNOME Shell. |

## For AI Agents

### Working In This Directory
Live files need the shipped extension in a private data home and a private `XDG_RUNTIME_DIR`; the harness is `../common/gnome_live.rs` and `../common/rerun.rs`. The extension is never installed in the user's session.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test gnome`. Live tests print `UNRUN` and return outside their session profile; a skipped test is not a pass. Never run them on the user's display or session bus.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
