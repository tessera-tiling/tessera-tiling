# crates/tessera-ui-gtk-toolkit/tests/preferences_window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Preferences window as a whole: chrome, actions, pages, banners, reload and keyboard behaviour.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``preferences_chrome.rs`, `preferences_frame_dialog.rs`, `sheet_chrome.rs`, `dialog_default.rs`, `dialog_fit_430.rs`` | Chrome and dialogs. |
| ``preferences_escape*.rs`` | Escape handling. |
| ``error_banner_behavior.rs`, `preferences_error_banner.rs`` | Error banner. |
| ``reload.rs`, `preferences_scheme_switch.rs`` | Reload and scheme switch. |
| ``xfce_*.rs`, `style_look_parity.rs`, `text_role_sizes.rs`` | XFCE and style parity. |
| ``about_health_strip.rs`, `preferences_about_refresh.rs`, `integration_group.rs`` | About and integration pages. |
| ``actions.rs`, `scoped_guards.rs`, `preferences_window_stacking.rs`, `preferences_toast_edge.rs`` | Actions, guards, stacking and toasts. |
| ``min_width_longest_locale.rs`, `mouse_unreachable.rs`, `radio_help_inset.rs`, `rows_conform.rs`, `shortcut_row_titles.rs`, `drawn_source.rs`` | Row, width and drawn-value checks. |
| ``described_after_mount.rs`` | A note describes its control only after the page is in a window. |
| ``input_method_after_destroy.rs`` | A destroyed window leaves no input method write behind. |
| ``preferences_escape.rs`` | Escape drops drafts before it closes the window. |
| ``preferences_escape_close.rs`` | Escape and a close request hide the window; Ctrl+K focuses the search. |
| ``preferences_escape_window.rs`` | Escape on the sidebar drops a draft, then closes. |
| ``row_padding.rs`` | Every list row keeps the core padding around wrapped text. |
| ``section_heading.rs`` | Section headings and descriptions of Rules and About read as the core declares. |
| ``shortcuts_search_width.rs`` | The Shortcuts search field fills the content column. |
| ``xfce_core_surfaces.rs`` | Xfce health strip, open fold and success verdict follow the core values. |
| ``xfce_narrow_chrome.rs`` | Narrow Xfce window: section caption and title bar. |
| ``xfce_rules_shortcuts_parity.rs`` | Xfce Rules and Shortcuts rows, marks and control heights. |
| ``xfce_shortcuts_tabs.rs`` | Xfce shortcut group tabs and row step. |
| ``xfce_theme_roles.rs`` | Xfce colours follow the named colours of the GTK theme. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/preferences_window/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
