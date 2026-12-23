# crates/tessera-ui-adwaita/tests/narrow_width

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The libadwaita Preferences window at narrow widths in every shipped catalog; one fixture (`fixture::open_at`) opens the window for each module.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/narrow_width.rs`. |
| `fixture.rs` | `open_at` window fixture. |
| `row_gap.rs` | Row text stands the core row gap from its controls. |
| `about_copy_button.rs, combo_value_narrow_height.rs, dark_page_margins.rs, header_title_narrow.rs, language_combo_value.rs, open_without_ring.rs, row_dropdown_weight.rs` | One narrow-width check each. |

## For AI Agents

### Working In This Directory
Test target `narrow_width`: `main.rs` `mod`s each file and includes `../support/narrow_width.rs`. Add a new test as a file plus a `mod` line in `main.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test narrow_width` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test narrow_width --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
