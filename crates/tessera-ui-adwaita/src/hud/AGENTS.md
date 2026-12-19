# crates/tessera-ui-adwaita/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test module for the HUD. The libadwaita provider reuses the GTK HUD, so this directory only checks that the HUD keeps its look once libadwaita is initialized.

## Key Files
| File | Description |
|---|---|
| `tests.rs` | Builds a plain notice HUD and walks the widget tree with `preferences::widgets::walk`. |

## For AI Agents

### Working In This Directory
Do not add HUD rendering here; the HUD belongs to `tessera-ui-gtk`.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --lib hud:: --run-ignored only` for the display-bound cases.

## Dependencies

### Internal
`tessera-ui::hud`, `tessera-core::geometry`, `tessera-i18n`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
