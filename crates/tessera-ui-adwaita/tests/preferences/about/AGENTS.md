# crates/tessera-ui-adwaita/tests/preferences/about

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The About identity card and Session card: each environment fact shows the text the core tree gives it, in the declared order.

## Key Files
| File | Description |
|---|---|
| `environment_chips.rs` | Environment chips of the About page. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`).

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences about:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
