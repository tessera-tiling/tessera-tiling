# crates/tessera-ui-adwaita/tests/preferences/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Shortcuts page in a real window: filter, recorder, "More options" row, base-combination toggle.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Fixtures and `mod` list. |
| `commands.rs, conflicts.rs, focus_walk.rs, geometry.rs, recording.rs` | Page behaviours. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`). Groups, order and refusal text are tested in `tessera-ui`, not here.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences shortcuts:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
