# crates/tessera-ui-gtk-toolkit/tests/preferences_navigation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Section navigation and accessibility of the Preferences window.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``a11y_headings_and_labelled_by.rs`, `a11y_keyboard_navigation_sections.rs`, `a11y_nav_label_truncation.rs`, `a11y_nav_rows_single_focus_stop.rs`` | Navigation accessibility. |
| ``nav_badge.rs`, `nav_group_header_shows_without_critical.rs`` | Badge and group header. |
| ``nav_search_parity.rs`` | Search parity. |
| ``page_switch_scroll.rs`` | A page switch starts at the top and takes the height of the shown page. |
| ``pages_open_without_critical.rs`` | Every page opens without a critical line of GTK. |
| ``preferences_hidpi_navigation.rs`, `preferences_sidebar_width.rs`, `responsive_widths_hierarchy.rs`` | Sizes and responsiveness. |
| ``preferences_nav_hint.rs`, `preferences_navigation_release.rs`, `preferences_navigation_settings.rs`` | Hint, release and settings behaviour. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/preferences_navigation/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_navigation --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
