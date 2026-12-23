# crates/tessera-ui-adwaita/tests/preferences/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Layouts page: gallery of layouts in the cycle, preview, where-to-use.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `Page` fixture and `mod` list. |
| `cards.rs, cycle.rs, detail.rs, main_area_card.rs, preview.rs, where_to_use.rs` | Page behaviours. |
| `preview_thumbnail.rs` | `pub(crate)` thumbnail helper. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`). The reset confirmation check is a separate `[[test]]` target, `../../reset_layouts_confirmation.rs`; run it with `--test reset_layouts_confirmation`.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences layouts:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
