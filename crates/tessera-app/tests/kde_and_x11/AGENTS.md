# crates/tessera-app/tests/kde_and_x11

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
KWin script test without a live session. Included by `tests/kde_and_x11.rs`.

## Key Files
| File | Description |
|---|---|
| `kwin_script_absent_daemon.rs` | The daemon when the KWin script is absent. The live KWin and X11 tests are in `smoke_kwin/` and `smoke_xfwm4/`. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test kde_and_x11`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
