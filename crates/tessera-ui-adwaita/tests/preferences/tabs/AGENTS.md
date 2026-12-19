# crates/tessera-ui-adwaita/tests/preferences/tabs

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Per-tab coverage of the Preferences window (debug, decorations, layout groups, look choice, ordering, refused choices, Shortcuts "All").

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Fixtures and `mod` list. |
| `debug.rs, decorations.rs, layouts_groups.rs, look_choice.rs, ordering.rs, refused_choices.rs, shortcuts_all.rs` | One tab concern each. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`).

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences tabs:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
