# crates/tessera-ui-adwaita/tests/preferences/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Layouts page: gallery of layouts in the cycle, preview, where-to-use, reset confirmation.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `Page` fixture and `mod` list. |
| `cards.rs, cycle.rs, detail.rs, main_area_card.rs, preview.rs, where_to_use.rs` | Page behaviours. |
| `preview_thumbnail.rs` | `pub(crate)` thumbnail helper. |
| `reset_confirmation.rs` | Own target `reset_layouts_confirmation` (counts process toplevels, so it must be alone in its process); not a `mod`. |

## For AI Agents

### Working In This Directory
Module of the `preferences` target (declared in `../main.rs`). `reset_confirmation.rs` is a separate `[[test]]` target in `Cargo.toml`; run it with `--test reset_layouts_confirmation`.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences layouts:: --run-ignored only --test-threads 1`

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-ui-linux-test-support` (`adwaita`).

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
