# crates/tessera-ui-adwaita/tests/preferences/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Rules page in a real window: switch, edit/remove buttons, "New rule", editor layer, default radios, feedback band.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Fixtures (`feedback`, `wait_for_feedback`) and `mod` list. |
| `editing.rs, order.rs, page.rs, row_height.rs, undo_retry.rs` | Page behaviours. |
| `empty.rs` | An empty rule list is a padded block in a list card. |
| `editor/` | Rule editor dialog tests (see `editor/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`). Order, sentences and tester verdicts are tested in `tessera-ui`, not here.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences rules:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
