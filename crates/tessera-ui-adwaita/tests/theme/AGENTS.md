# crates/tessera-ui-adwaita/tests/theme

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Colour scheme of the libadwaita window: light and dark XFCE themes, live scheme switch, contrast of the selected row, portal `color-scheme`.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/theme.rs`. |
| `color_scheme.rs` | Local theme classification and the live theme reads before libadwaita starts. |
| `light_dark.rs, conflict_badge_contrast.rs, dark_theme_foreground.rs, scheme_switch_live.rs, search_bar_light.rs, secondary_text_follows_window_fg.rs, selected_row_contrast.rs` | Scheme and contrast checks. |
| `painted_controls.rs` | Chips, the search key and tags, read from the pixels they paint. |
| `portal_color_scheme.rs` | Portal source; run with `-- portal_color_scheme:: --ignored` in the `x11-portal` live session. |

## For AI Agents

### Working In This Directory
Test target `theme`: `main.rs` `mod`s each file and includes `../support/theme.rs`. Add a new test as a file plus a `mod` line in `main.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test theme` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test theme --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
