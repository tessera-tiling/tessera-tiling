# crates/tessera-app/tests/kde_and_x11

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
KWin script and X11 live/open-windows tests. Included by `tests/kde_and_x11.rs`.

## Key Files
| File | Description |
|---|---|
| `kwin_debug_windows.rs, kwin_script_absent_daemon.rs, kwin_script_absent_live.rs, kwin_tessera_log_live.rs` | KWin script handling and logging. |
| `open_windows_x11_live.rs` | Open-windows listing on a live X display. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test kde_and_x11`. Live tests print `UNRUN` and return outside their session profile; a skipped test is not a pass. Never run them on the user's display or session bus.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
