# crates/tessera-ui-adwaita/tests/preferences/spacing

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Spacing page: gap between windows, screen edges, usable area, title bars; one distance edits four edges, per-side values are shown read-only.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Fixtures and `mod` list. |
| `edges_order.rs, preview.rs, spacing_preview_width.rs` | Page behaviours. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`).

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences spacing:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
