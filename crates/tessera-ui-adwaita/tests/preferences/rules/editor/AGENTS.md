# crates/tessera-ui-adwaita/tests/preferences/rules/editor

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Tests of the rule editor dialog (`AdwDialog`) opened from the Rules page.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `open_editor`, field and window lookup helpers. |
| `layout.rs` | Editor layout checks. |

## For AI Agents

### Working In This Directory
Module of `preferences::rules`; `mod.rs` starts with `use super::*`.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences rules::editor:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
