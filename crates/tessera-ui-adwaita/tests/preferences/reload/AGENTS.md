# crates/tessera-ui-adwaita/tests/preferences/reload

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Reload flows: focus that survives a rebuild and a window replaced by one of the same model.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Declares `focus`, `window`. |
| `focus.rs` | Focus kept across rebuild (checks `X11Display` `_NET_WM_USER_TIME`). |
| `window.rs` | Window replacement. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`).

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences reload:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
